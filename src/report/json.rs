//! JSON report (hand-escaped, no serde dependency).

use crate::analysis::aggregate::{
    bom_files, by_language, case_collisions, complexity_buckets, dependency_crosscheck, eol_stats,
    function_stats, generated_files, git_hotspots, license_stats, longest_functions,
    minified_files, most_complex_functions, test_ratio, top_public_files, totals,
};
use crate::analysis::clones::{clone_pairs, clone_pairs_type2};
use crate::analysis::imports::build_graph;
use crate::collect::{ScanReport, MARKERS};
use crate::format::json_escape as jesc;

pub fn render_json(
    report: &ScanReport,
    top_n: usize,
    diff: Option<&crate::analysis::diff::DiffReport>,
) -> String {
    let files = &report.files;
    let (lines, code, blank, comment, bytes) = totals(files);
    let langs = by_language(files);
    let ratio = test_ratio(files);
    let fns = function_stats(files);
    let eol = eol_stats(files);
    let marker_totals: Vec<u32> = MARKERS
        .iter()
        .enumerate()
        .map(|(i, _)| files.iter().map(|f| f.markers[i]).sum())
        .collect();
    let cross = dependency_crosscheck(files, &report.dependencies, &report.own_packages);

    let mut s = String::from("{\n");
    s.push_str(&format!(
        "  \"root\": \"{}\",\n",
        jesc(&report.root.display().to_string())
    ));
    s.push_str("  \"totals\": {");
    s.push_str(&format!(
        "\"files\": {}, \"lines\": {}, \"code\": {}, \"blank\": {}, \"comment\": {}, \"bytes\": {}, \"markers\": {{",
        files.len(), lines, code, blank, comment, bytes
    ));
    for (i, m) in MARKERS.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!(
            " \"{}\": {}",
            m.to_ascii_lowercase(),
            marker_totals[i]
        ));
    }
    s.push_str("}},\n");

    s.push_str("  \"languages\": [\n");
    for (i, l) in langs.iter().enumerate() {
        if i > 0 {
            s.push_str(",\n");
        }
        s.push_str(&format!(
            "    {{\"name\": \"{}\", \"files\": {}, \"lines\": {}, \"code\": {}, \"blank\": {}, \"comment\": {}, \"bytes\": {}, \"markers\": {}, \"test_files\": {}, \"test_code\": {}}}",
            jesc(&l.name), l.files, l.lines, l.code, l.blank, l.comment, l.bytes, l.markers, l.test_files, l.test_code
        ));
    }
    s.push_str("\n  ],\n");

    let mut largest: Vec<_> = files.iter().collect();
    largest.sort_by_key(|f| std::cmp::Reverse(f.bytes));
    s.push_str("  \"largest_files\": [\n");
    for (i, f) in largest.iter().take(top_n).enumerate() {
        if i > 0 {
            s.push_str(",\n");
        }
        s.push_str(&format!(
            "    {{\"path\": \"{}\", \"language\": \"{}\", \"bytes\": {}, \"lines\": {}, \"code\": {}}}",
            jesc(&f.rel_path), jesc(&f.lang), f.bytes, f.lines, f.code
        ));
    }
    s.push_str("\n  ],\n");

    s.push_str(&format!(
        "  \"test_ratio\": {{\"prod_files\": {}, \"test_files\": {}, \"prod_code\": {}, \"test_code\": {}, \"test_share_pct\": {:.1}}},\n",
        ratio.prod_files, ratio.test_files, ratio.prod_code, ratio.test_code, ratio.test_share_pct()
    ));
    s.push_str(&format!(
        "  \"functions\": {{\"total\": {}, \"avg_len\": {:.1}, \"median_len\": {}, \"max_len\": {}, \"over_50\": {}, \"over_100\": {}, \"documented\": {}, \"public_total\": {}, \"avg_complexity\": {:.1}, \"max_complexity\": {}, \"complex_over_10\": {}, \"longest\": [",
        fns.total, fns.avg_len, fns.median_len, fns.max_len, fns.over_50, fns.over_100, fns.documented, fns.public_total, fns.avg_complexity, fns.max_complexity, fns.complex_over_10
    ));
    for (i, (file, name, line, len)) in longest_functions(files, top_n).iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!(
            "{{\"path\": \"{}\", \"name\": \"{}\", \"start_line\": {}, \"len_lines\": {}}}",
            jesc(file),
            jesc(name),
            line,
            len
        ));
    }
    s.push_str(" ]},\n");
    s.push_str("  \"most_complex\": [");
    for (i, (file, name, line, len, cx)) in most_complex_functions(files, top_n).iter().enumerate()
    {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!(
            "{{\"path\": \"{}\", \"name\": \"{}\", \"start_line\": {}, \"len_lines\": {}, \"complexity\": {}}}",
            jesc(file),
            jesc(name),
            line,
            len,
            cx
        ));
    }
    s.push_str("],\n  \"complexity_buckets\": [");
    for (i, (label, c)) in complexity_buckets(files).iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!(
            "{{\"bucket\": \"{}\", \"count\": {}}}",
            jesc(label),
            c
        ));
    }
    s.push_str("],\n  \"top_public_files\": [");
    for (i, (path, c)) in top_public_files(files, top_n).iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!(
            "{{\"path\": \"{}\", \"public_functions\": {}}}",
            jesc(path),
            c
        ));
    }
    s.push_str("],\n");
    let lic = license_stats(files);
    s.push_str(&format!(
        "  \"hygiene\": {{\"crlf_files\": {}, \"lf_files\": {}, \"mixed_files\": {}, \"tab_files\": {}, \"space_files\": {}, \"skipped_invalid_utf8\": {}, \"license_files\": {}, \"license_total\": {}}},\n",
        eol.crlf_files, eol.lf_files, eol.mixed_files, eol.tab_files, eol.space_files,
        report.skipped_invalid_utf8, lic.with_header, lic.total
    ));
    {
        let list_field = |name: &str, items: &[String]| -> String {
            let inner: Vec<String> = items
                .iter()
                .take(top_n)
                .map(|p| format!("\"{}\"", jesc(p)))
                .collect();
            format!("  \"{}\": [{}],\n", name, inner.join(","))
        };
        s.push_str(&list_field("generated_files", &generated_files(files)));
        s.push_str(&list_field("minified_files", &minified_files(files)));
        s.push_str(&list_field("bom_files", &bom_files(files)));
        s.push_str(&list_field("empty_dirs", &report.empty_dirs));
        s.push_str("  \"case_collisions\": [");
        for (i, (key, paths)) in case_collisions(files).iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            let joined: Vec<String> = paths.iter().map(|p| format!("\"{}\"", jesc(p))).collect();
            s.push_str(&format!(
                "{{\"path\": \"{}\", \"paths\": [{}]}}",
                jesc(key),
                joined.join(",")
            ));
        }
        s.push_str("],\n");
    }
    s.push_str("  \"dependencies\": [");
    for (i, d) in report.dependencies.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!(
            "{{\"ecosystem\": \"{}\", \"name\": \"{}\", \"kind\": \"{}\"}}",
            jesc(&d.ecosystem),
            jesc(&d.name),
            jesc(&d.kind)
        ));
    }
    s.push_str("],\n");
    s.push_str("  \"dependency_crosscheck\": {\"unused\": [");
    for (i, d) in cross.unused.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!(
            "{{\"ecosystem\": \"{}\", \"name\": \"{}\", \"kind\": \"{}\"}}",
            jesc(&d.ecosystem),
            jesc(&d.name),
            jesc(&d.kind)
        ));
    }
    s.push_str("], \"missing\": [");
    for (i, d) in cross.missing.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!(
            "{{\"ecosystem\": \"{}\", \"name\": \"{}\", \"kind\": \"{}\"}}",
            jesc(&d.ecosystem),
            jesc(&d.name),
            jesc(&d.kind)
        ));
    }
    s.push_str("]},\n");
    {
        let gaps = crate::languages::test_gaps(files);
        s.push_str("  \"test_gaps\": {\"prod_without_test\": [");
        for (i, p) in gaps.prod_without_test.iter().take(top_n).enumerate() {
            if i > 0 {
                s.push(',');
            }
            s.push_str(&format!("\"{}\"", jesc(p)));
        }
        s.push_str("], \"tests_without_assert\": [");
        for (i, p) in gaps.tests_without_assert.iter().take(top_n).enumerate() {
            if i > 0 {
                s.push(',');
            }
            s.push_str(&format!("\"{}\"", jesc(p)));
        }
        s.push_str("]},\n");
    }

    match &report.git {
        Some(git) => {
            s.push_str(&format!(
                "  \"git\": {{\"commits\": {}, \"recent_30d\": {}, \"recent_90d\": {}, \"contributors\": [",
                git.commits, git.recent_30d, git.recent_90d
            ));
            for (i, (name, count)) in git.contributors.iter().enumerate() {
                if i > 0 {
                    s.push(',');
                }
                s.push_str(&format!(
                    "{{\"name\": \"{}\", \"commits\": {}}}",
                    jesc(name),
                    count
                ));
            }
            s.push_str("], \"daily\": [");
            for (i, d) in git.daily.iter().enumerate() {
                if i > 0 {
                    s.push(',');
                }
                s.push_str(&format!(
                    "{{\"date\": \"{}\", \"commits\": {}, \"additions\": {}, \"deletions\": {}, \"net\": {}, \"churn\": {}, \"files\": {}, \"authors\": {}, \"new_file_additions\": {}}}",
                    jesc(&d.date), d.commits, d.additions, d.deletions, d.net(), d.churn(), d.files, d.authors, d.new_file_additions
                ));
            }
            s.push_str("], \"hotspots\": [");
            for (i, h) in git_hotspots(files, git, top_n).iter().enumerate() {
                if i > 0 {
                    s.push(',');
                }
                s.push_str(&format!(
                    "{{\"path\": \"{}\", \"churn\": {}, \"additions\": {}, \"deletions\": {}, \"commits\": {}, \"code_lines\": {}, \"last_commit_ts\": {}, \"score\": {}}}",
                    jesc(&h.path), h.churn, h.additions, h.deletions, h.commits, h.code,
                    h.last_ts, h.score
                ));
            }
            s.push_str("], \"oldest_markers\": [");
            for (i, m) in crate::analysis::git::oldest_markers(git, top_n)
                .iter()
                .enumerate()
            {
                if i > 0 {
                    s.push(',');
                }
                s.push_str(&format!(
                    "{{\"path\": \"{}\", \"line\": {}, \"marker\": \"{}\", \"author\": \"{}\", \"timestamp\": {}, \"date\": \"{}\", \"age_days\": {}}}",
                    jesc(&m.path), m.line, jesc(&m.marker), jesc(&m.author), m.timestamp, jesc(&m.date), m.age_days
                ));
            }
            s.push_str("], \"ownership\": [");
            for (i, o) in crate::analysis::git::ownership_by_dir(files, git)
                .iter()
                .enumerate()
            {
                if i > 0 {
                    s.push(',');
                }
                s.push_str(&format!(
                    "{{\"dir\": \"{}\", \"tracked_files\": {}, \"commits\": {}, \"authors\": {}, \"top_author\": \"{}\", \"top_share_pct\": {:.1}, \"bus_factor_50\": {}}}",
                    jesc(&o.dir), o.tracked_files, o.commits, o.authors, jesc(&o.top_author), o.top_share_pct, o.bus_factor_50
                ));
            }
            s.push_str("]},");
        }
        None => s.push_str("  \"git\": null,"),
    }
    s.push_str("\n  \"clones\": [");
    for (i, p) in clone_pairs(files, top_n).iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!(
            "{{\"file_a\": \"{}\", \"file_b\": \"{}\", \"shared_shingles\": {}, \"containment_pct\": {:.1}, \"est_lines\": {}}}",
            jesc(&p.file_a), jesc(&p.file_b), p.shared_shingles, p.containment_pct, p.est_lines
        ));
    }
    s.push_str("],\n");
    s.push_str("  \"clones_type2\": [");
    {
        let type1_keys: std::collections::HashSet<(String, String)> = clone_pairs(files, top_n)
            .iter()
            .map(|p| (p.file_a.clone(), p.file_b.clone()))
            .collect();
        let type2_only: Vec<_> = clone_pairs_type2(files, top_n)
            .into_iter()
            .filter(|p| !type1_keys.contains(&(p.file_a.clone(), p.file_b.clone())))
            .collect();
        for (i, p) in type2_only.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            s.push_str(&format!(
                "{{\"file_a\": \"{}\", \"file_b\": \"{}\", \"shared_shingles\": {}, \"containment_pct\": {:.1}, \"est_lines\": {}}}",
                jesc(&p.file_a), jesc(&p.file_b), p.shared_shingles, p.containment_pct, p.est_lines
            ));
        }
    }
    s.push_str("],\n");

    {
        let graph = build_graph(files);
        s.push_str(&format!(
            "  \"imports\": {{\"internal_edges\": {}, \"external_imports\": {}, \"external_specs\": [",
            graph.internal_count(),
            graph.external_count()
        ));
        for (i, (spec, count)) in graph.external_specs(top_n).iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            s.push_str(&format!(
                "{{\"spec\": \"{}\", \"count\": {}}}",
                jesc(spec),
                count
            ));
        }
        s.push_str("], \"fan_in\": [");
        for (i, (path, count)) in graph.fan_in(top_n).iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            s.push_str(&format!(
                "{{\"path\": \"{}\", \"count\": {}}}",
                jesc(path),
                count
            ));
        }
        s.push_str("], \"fan_out\": [");
        for (i, (path, count)) in graph.fan_out(top_n).iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            s.push_str(&format!(
                "{{\"path\": \"{}\", \"count\": {}}}",
                jesc(path),
                count
            ));
        }
        s.push_str("], \"top_pairs\": [");
        for (i, (a, b, count)) in graph.top_pairs(top_n).iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            s.push_str(&format!(
                "{{\"from\": \"{}\", \"to\": \"{}\", \"count\": {}}}",
                jesc(a),
                jesc(b),
                count
            ));
        }
        s.push_str("], \"cycles\": [");
        for (i, cycle) in graph.cycles.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            let names: Vec<String> = cycle.iter().map(|n| format!("\"{}\"", jesc(n))).collect();
            s.push_str(&format!("[{}]", names.join(",")));
        }
        s.push_str("], \"package_edges\": {");
        s.push_str(&format!(
            "\"intra\": {}, \"inter\": {}, \"inter_ratio\": {:.4}}}, \"packages\": [",
            graph.intra_edges,
            graph.inter_edges,
            graph.inter_ratio()
        ));
        for (i, p) in graph.packages.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            s.push_str(&format!(
                "{{\"name\": \"{}\", \"files\": {}, \"intra\": {}, \"inter_out\": {}, \"inter_in\": {}, \"ca\": {}, \"ce\": {}, \"instability\": {:.2}}}",
                jesc(&p.name), p.files, p.intra, p.inter_out, p.inter_in, p.ca, p.ce, p.instability()
            ));
        }
        s.push_str("], \"package_pairs\": [");
        for (i, (a, b, count)) in graph.package_pairs(usize::MAX).iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            s.push_str(&format!(
                "{{\"from\": \"{}\", \"to\": \"{}\", \"count\": {}}}",
                jesc(a),
                jesc(b),
                count
            ));
        }
        s.push_str("], \"package_matrix\": [");
        for (i, (a, b, count)) in graph.package_matrix.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            s.push_str(&format!(
                "{{\"from\": \"{}\", \"to\": \"{}\", \"intra\": {}, \"count\": {}}}",
                jesc(a),
                jesc(b),
                a == b,
                count
            ));
        }
        s.push_str("], \"package_cycles\": [");
        for (i, cycle) in graph.package_cycles.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            let names: Vec<String> = cycle.iter().map(|n| format!("\"{}\"", jesc(n))).collect();
            s.push_str(&format!("[{}]", names.join(",")));
        }
        s.push_str("]},");
    }
    s.push('\n');

    match diff {
        Some(d) => {
            let metric = |m: crate::analysis::diff::MetricDelta| -> String {
                format!(
                    "{{\"baseline\": {}, \"current\": {}, \"delta\": {}}}",
                    m.baseline,
                    m.current,
                    m.delta()
                )
            };
            s.push_str(&format!(
                "  \"diff\": {{\"baseline_root\": \"{}\", \"totals\": {{",
                jesc(&d.baseline_root)
            ));
            s.push_str(&format!(
                "\"files\": {}, \"lines\": {}, \"code\": {}, \"blank\": {}, \"comment\": {}, \"bytes\": {}, \"max_file_code\": {}, \"max_function_len\": {mini}}}",
                metric(d.files),
                metric(d.lines),
                metric(d.code),
                metric(d.blank),
                metric(d.comment),
                metric(d.bytes),
                metric(d.max_file_code),
                mini = metric(d.max_function_len)
            ));
            s.push_str(", \"markers\": {");
            for (i, name) in ["todo", "fixme", "hack", "xxx"].iter().enumerate() {
                if i > 0 {
                    s.push_str(", ");
                }
                s.push_str(&format!("\"{name}\": {}", metric(d.markers[i])));
            }
            s.push_str(&format!(
                "}}, \"markers_total\": {}, \"clones\": {}, \"cycles\": {{\"file\": {}, \"package\": {}}}, \"languages\": [",
                metric(d.markers_total),
                metric(d.clones),
                metric(d.file_cycles),
                metric(d.package_cycles)
            ));
            for (i, l) in d.languages.iter().enumerate() {
                if i > 0 {
                    s.push(',');
                }
                s.push_str(&format!(
                    "{{\"name\": \"{}\", \"baseline_files\": {}, \"current_files\": {}, \"baseline_code\": {}, \"current_code\": {}, \"delta\": {}}}",
                    jesc(&l.name),
                    l.baseline_files,
                    l.current_files,
                    l.baseline_code,
                    l.current_code,
                    l.delta_code()
                ));
            }
            s.push_str("], \"hotspots\": [");
            for (i, h) in d.hotspots.iter().enumerate() {
                if i > 0 {
                    s.push(',');
                }
                s.push_str(&format!(
                    "{{\"path\": \"{}\", \"baseline_churn\": {}, \"current_churn\": {}, \"delta\": {}, \"is_new\": {}}}",
                    jesc(&h.path),
                    h.baseline,
                    h.current,
                    h.delta(),
                    h.is_new
                ));
            }
            s.push_str("]},\n");
        }
        None => s.push_str("  \"diff\": null,\n"),
    }
    s.push_str(&format!(
        "  \"skipped_binary\": {},\n  \"skipped_large\": {},\n  \"errors\": [{}]\n}}\n",
        report.skipped_binary,
        report.skipped_large,
        report
            .errors
            .iter()
            .map(|e| format!("\"{}\"", jesc(e)))
            .collect::<Vec<_>>()
            .join(", ")
    ));
    s
}
