//! Markdown summary report (for PR comments): the same headline
//! numbers as the text report, in Markdown tables.

use crate::analysis::aggregate::{
    bom_files, by_language, case_collisions, dependency_crosscheck, duplicates, eol_stats,
    function_stats, generated_files, git_hotspots, license_stats, longest_functions,
    minified_files, most_complex_functions, test_ratio, totals,
};
use crate::analysis::clones::{clone_pairs, clone_pairs_type2};
use crate::analysis::imports::build_graph;
use crate::collect::ScanReport;
use crate::format::{fmt_time, human_bytes, num, pct};

fn md_cell(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ")
}

fn signed(v: i64) -> String {
    if v >= 0 {
        format!("+{}", num(v as u64))
    } else {
        format!("-{}", num(v.unsigned_abs()))
    }
}

pub fn render_md(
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
    let mut s = String::new();
    s.push_str(&format!(
        "# Codebase stats — {}\n\n",
        md_cell(&report.root.display().to_string())
    ));
    s.push_str(&format!(
        "_Generated {} by codebase-stats {} (static analysis; see HTML/JSON reports for full detail)._\n\n",
        fmt_time(std::time::SystemTime::now()),
        env!("CARGO_PKG_VERSION")
    ));

    s.push_str("## Totals\n\n");
    s.push_str("| Metric | Value |\n|---|---|\n");
    s.push_str(&format!("| Files | {} |\n", num(files.len() as u64)));
    s.push_str(&format!("| Code lines | {} |\n", num(code as u64)));
    s.push_str(&format!("| Comment lines | {} |\n", num(comment as u64)));
    s.push_str(&format!("| Blank lines | {} |\n", num(blank as u64)));
    s.push_str(&format!("| Total lines | {} |\n", num(lines as u64)));
    s.push_str(&format!("| Size | {} |\n", human_bytes(bytes)));
    let markers: u32 = files.iter().map(|f| f.marker_total()).sum();
    s.push_str(&format!(
        "| TODO/FIXME/HACK/XXX markers | {} |\n\n",
        num(markers as u64)
    ));

    s.push_str("## Languages\n\n");
    s.push_str("| Language | Files | Code | Share |\n|---|---:|---:|---:|\n");
    for l in &langs {
        s.push_str(&format!(
            "| {} | {} | {} | {} |\n",
            md_cell(&l.name),
            num(l.files as u64),
            num(l.code as u64),
            pct(l.code as u64, code.max(1) as u64)
        ));
    }
    s.push('\n');

    s.push_str("## Tests & functions\n\n");
    s.push_str(&format!(
        "- Test code: {} lines in {} files ({:.1}% of code)\n",
        num(ratio.test_code as u64),
        num(ratio.test_files as u64),
        ratio.test_share_pct()
    ));
    s.push_str(&format!(
        "- Functions: {} detected, avg {:.1} lines, max {}\n",
        num(fns.total as u64),
        fns.avg_len,
        num(fns.max_len as u64)
    ));
    s.push_str(&format!(
        "- Complexity (est.): avg {:.1}, max {}, {} functions over 10\n",
        fns.avg_complexity,
        num(fns.max_complexity as u64),
        num(fns.complex_over_10 as u64)
    ));
    s.push_str(&format!(
        "- Documented: {} of {} functions; public/exported: {}\n",
        num(fns.documented as u64),
        num(fns.total as u64),
        num(fns.public_total as u64)
    ));
    for (file, name, line, len) in longest_functions(files, 5) {
        s.push_str(&format!(
            "- Longest: {} lines — `{}` ({}:{} )\n",
            num(len as u64),
            md_cell(&name),
            md_cell(&file),
            line
        ));
    }
    for (file, name, line, _len, cx) in most_complex_functions(files, 3) {
        s.push_str(&format!(
            "- Most complex: {} — `{}` ({}:{} )\n",
            num(cx as u64),
            md_cell(&name),
            md_cell(&file),
            line
        ));
    }
    {
        let gaps = crate::languages::test_gaps(files);
        if !gaps.prod_without_test.is_empty() {
            s.push_str(&format!(
                "- Production files without a paired test ({}): {}\n",
                num(gaps.prod_without_test.len() as u64),
                gaps.prod_without_test
                    .iter()
                    .take(5)
                    .map(|p| format!("`{}`", md_cell(p)))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        if !gaps.tests_without_assert.is_empty() {
            s.push_str(&format!(
                "- Test files without assert/expect ({}): {}\n",
                num(gaps.tests_without_assert.len() as u64),
                gaps.tests_without_assert
                    .iter()
                    .take(5)
                    .map(|p| format!("`{}`", md_cell(p)))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
    }
    s.push('\n');

    s.push_str("## Hygiene\n\n");
    s.push_str(&format!(
        "- EOL/indent: {} CRLF, {} LF, {} mixed; {} tab-indented, {} space-indented files\n",
        num(eol.crlf_files as u64),
        num(eol.lf_files as u64),
        num(eol.mixed_files as u64),
        num(eol.tab_files as u64),
        num(eol.space_files as u64)
    ));
    {
        let lic = license_stats(files);
        s.push_str(&format!(
            "- License headers: {} of {} files\n",
            num(lic.with_header as u64),
            num(lic.total as u64)
        ));
    }
    {
        let gen = generated_files(files);
        if !gen.is_empty() {
            s.push_str(&format!(
                "- Generated files ({}): {}\n",
                num(gen.len() as u64),
                gen.iter()
                    .take(5)
                    .map(|p| format!("`{}`", md_cell(p)))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        let min = minified_files(files);
        if !min.is_empty() {
            s.push_str(&format!(
                "- Minified-looking files ({}): {}\n",
                num(min.len() as u64),
                min.iter()
                    .take(5)
                    .map(|p| format!("`{}`", md_cell(p)))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        let bom = bom_files(files);
        if !bom.is_empty() {
            s.push_str(&format!(
                "- Files with UTF-8 BOM ({}): {}\n",
                num(bom.len() as u64),
                bom.iter()
                    .take(5)
                    .map(|p| format!("`{}`", md_cell(p)))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        if !report.empty_dirs.is_empty() {
            s.push_str(&format!(
                "- Empty directories ({}): {}\n",
                num(report.empty_dirs.len() as u64),
                report
                    .empty_dirs
                    .iter()
                    .take(5)
                    .map(|p| format!("`{}`", md_cell(p)))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        let coll = case_collisions(files);
        if !coll.is_empty() {
            s.push_str(&format!(
                "- Case-collision paths ({}): {}\n",
                num(coll.len() as u64),
                coll.iter()
                    .take(5)
                    .map(|(k, _)| format!("`{}`", md_cell(k)))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
    }
    let dup_groups = duplicates(files);
    s.push_str(&format!(
        "- Duplicate file groups: {}\n\n",
        num(dup_groups.len() as u64)
    ));

    if let Some(git) = &report.git {
        s.push_str("## Git history\n\n");
        s.push_str(&format!(
            "- Commits: {} ({} contributors; last 30d {}, last 90d {})\n",
            num(git.commits as u64),
            num(git.contributors.len() as u64),
            num(git.recent_30d as u64),
            num(git.recent_90d as u64)
        ));
        let hotspots = git_hotspots(files, git, 5);
        if !hotspots.is_empty() {
            s.push_str("\n| Hotspot | Churn | Commits |\n|---|---:|---:|\n");
            for h in &hotspots {
                s.push_str(&format!(
                    "| `{}` | {} | {} |\n",
                    md_cell(&h.path),
                    num(h.churn),
                    num(h.commits as u64)
                ));
            }
        }
        for m in crate::analysis::git::oldest_markers(git, 3) {
            s.push_str(&format!(
                "- Oldest marker `{}`:{} {} — {} days ({}, {})\n",
                md_cell(&m.path),
                m.line,
                md_cell(&m.marker),
                num(m.age_days),
                md_cell(&m.author),
                md_cell(&m.date)
            ));
        }
        for o in crate::analysis::git::ownership_by_dir(files, git)
            .iter()
            .take(3)
        {
            s.push_str(&format!(
                "- Ownership `{}`: {} commits, top {} ({:.0}%), bus factor {}\n",
                md_cell(&o.dir),
                num(o.commits as u64),
                md_cell(&o.top_author),
                o.top_share_pct,
                num(o.bus_factor_50 as u64)
            ));
        }
        s.push('\n');
    }

    let pairs = clone_pairs(files, 5);
    if !pairs.is_empty() {
        s.push_str("## Clone blocks\n\n");
        for p in &pairs {
            s.push_str(&format!(
                "- `{}` <-> `{}`: {} shared blocks (~{} lines, {:.0}% containment)\n",
                md_cell(&p.file_a),
                md_cell(&p.file_b),
                num(p.shared_shingles as u64),
                num(p.est_lines as u64),
                p.containment_pct
            ));
        }
        s.push('\n');
    }
    {
        let type1_keys: std::collections::HashSet<(String, String)> = pairs
            .iter()
            .map(|p| (p.file_a.clone(), p.file_b.clone()))
            .collect();
        let type2_only: Vec<_> = clone_pairs_type2(files, 5)
            .into_iter()
            .filter(|p| !type1_keys.contains(&(p.file_a.clone(), p.file_b.clone())))
            .collect();
        if !type2_only.is_empty() {
            s.push_str("## Clone blocks (renamed identifiers, type-2)\n\n");
            for p in &type2_only {
                s.push_str(&format!(
                    "- `{}` <-> `{}`: {} shared blocks (~{} lines, {:.0}% containment)\n",
                    md_cell(&p.file_a),
                    md_cell(&p.file_b),
                    num(p.shared_shingles as u64),
                    num(p.est_lines as u64),
                    p.containment_pct
                ));
            }
            s.push('\n');
        }
    }

    let graph = build_graph(files);
    if graph.has_imports() {
        s.push_str("## Imports & coupling\n\n");
        s.push_str(&format!(
            "- Internal edges: {}; external imports: {}\n",
            num(graph.internal_count() as u64),
            num(graph.external_count() as u64)
        ));
        if !graph.packages.is_empty() {
            s.push_str(&format!(
                "- Packages: {} (intra {} edges, inter {} edges, inter ratio {:.1}%)\n",
                num(graph.packages.len() as u64),
                num(graph.intra_edges as u64),
                num(graph.inter_edges as u64),
                graph.inter_ratio() * 100.0
            ));
        }
        if !graph.cycles.is_empty() {
            s.push_str(&format!(
                "- **File cycles: {}**\n",
                num(graph.cycles.len() as u64)
            ));
        }
        if !graph.package_cycles.is_empty() {
            s.push_str(&format!(
                "- **Package cycles: {}**\n",
                num(graph.package_cycles.len() as u64)
            ));
        }
        s.push('\n');
    }

    let cross = dependency_crosscheck(files, &report.dependencies, &report.own_packages);
    if !cross.unused.is_empty() || !cross.missing.is_empty() {
        s.push_str("## Dependency cross-check\n\n");
        for d in cross.unused.iter().take(10) {
            s.push_str(&format!(
                "- Unused declared: {} `{}` ({})\n",
                md_cell(&d.ecosystem),
                md_cell(&d.name),
                md_cell(&d.kind)
            ));
        }
        for d in cross.missing.iter().take(10) {
            s.push_str(&format!(
                "- Imported but not declared: {} `{}`\n",
                md_cell(&d.ecosystem),
                md_cell(&d.name)
            ));
        }
        s.push('\n');
    }

    let mut largest: Vec<_> = files.iter().collect();
    largest.sort_by_key(|f| std::cmp::Reverse(f.bytes));
    s.push_str("## Largest files\n\n");
    s.push_str("| File | Size | Code lines |\n|---|---:|---:|\n");
    for f in largest.iter().take(top_n.min(10)) {
        s.push_str(&format!(
            "| `{}` | {} | {} |\n",
            md_cell(&f.rel_path),
            human_bytes(f.bytes),
            num(f.code as u64)
        ));
    }
    s.push('\n');

    if let Some(d) = diff {
        s.push_str("## Diff vs baseline\n\n");
        s.push_str(&format!("Baseline: `{}`\n\n", md_cell(&d.baseline_root)));
        s.push_str("| Metric | Baseline | Current | Delta |\n|---|---:|---:|---:|\n");
        let row = |label: &str, m: crate::analysis::diff::MetricDelta| -> String {
            format!(
                "| {} | {} | {} | {} |\n",
                label,
                num(m.baseline as u64),
                num(m.current as u64),
                signed(m.delta())
            )
        };
        s.push_str(&row("Files", d.files));
        s.push_str(&row("Code lines", d.code));
        s.push_str(&row("Total lines", d.lines));
        s.push_str(&row("Markers (total)", d.markers_total));
        s.push_str(&row("Clone pairs", d.clones));
        s.push_str(&row("File cycles", d.file_cycles));
        s.push_str(&row("Package cycles", d.package_cycles));
        s.push_str(&row("Max file code lines", d.max_file_code));
        s.push_str(&row("Max function length", d.max_function_len));
        let lang_deltas: Vec<_> = d.languages.iter().filter(|l| l.delta_code() != 0).collect();
        if !lang_deltas.is_empty() {
            s.push_str(
                "\n| Language | Baseline code | Current code | Delta |\n|---|---:|---:|---:|\n",
            );
            for l in lang_deltas.iter().take(10) {
                s.push_str(&format!(
                    "| {} | {} | {} | {} |\n",
                    md_cell(&l.name),
                    num(l.baseline_code as u64),
                    num(l.current_code as u64),
                    signed(l.delta_code())
                ));
            }
        }
        s.push('\n');
    }
    s
}
