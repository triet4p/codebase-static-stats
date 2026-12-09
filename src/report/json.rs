//! JSON report (hand-escaped, no serde dependency).

use crate::analysis::aggregate::{
    by_language, dependency_crosscheck, eol_stats, function_stats, git_hotspots, longest_functions,
    test_ratio, totals,
};
use crate::analysis::clones::clone_pairs;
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
        "  \"functions\": {{\"total\": {}, \"avg_len\": {:.1}, \"median_len\": {}, \"max_len\": {}, \"over_50\": {}, \"over_100\": {}, \"longest\": [",
        fns.total, fns.avg_len, fns.median_len, fns.max_len, fns.over_50, fns.over_100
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
    s.push_str(&format!(
        "  \"hygiene\": {{\"crlf_files\": {}, \"lf_files\": {}, \"mixed_files\": {}, \"tab_files\": {}, \"space_files\": {}, \"skipped_invalid_utf8\": {}}},\n",
        eol.crlf_files, eol.lf_files, eol.mixed_files, eol.tab_files, eol.space_files,
        report.skipped_invalid_utf8
    ));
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
