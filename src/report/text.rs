//! Plain-text report for stdout.

use crate::analysis::aggregate::{
    bom_files, by_language, case_collisions, dependencies_by_ecosystem, dependency_crosscheck,
    duplicates, eol_stats, function_stats, generated_files, git_hotspots, license_stats,
    longest_functions, minified_files, most_complex_functions, test_ratio, totals,
};
use crate::analysis::clones::{clone_pairs, clone_pairs_type2};
use crate::analysis::imports::build_graph;
use crate::collect::ScanReport;
use crate::format::{fmt_time, human_bytes, num, pct};

pub fn render_text(
    report: &ScanReport,
    diff: Option<&crate::analysis::diff::DiffReport>,
) -> String {
    let files = &report.files;
    let (lines, code, blank, comment, bytes) = totals(files);
    let langs = by_language(files);
    let total_markers: u32 = files.iter().map(|f| f.marker_total()).sum();
    let ratio = test_ratio(files);
    let fns = function_stats(files);
    let eol = eol_stats(files);

    let mut s = String::new();
    s.push_str(&format!("Codebase stats: {}\n", report.root.display()));
    s.push_str(&format!(
        "Files: {}  Code: {}  Comment: {}  Blank: {}  Total: {}  Size: {}\n",
        num(files.len() as u64),
        num(code as u64),
        num(comment as u64),
        num(blank as u64),
        num(lines as u64),
        human_bytes(bytes)
    ));
    s.push_str(&format!(
        "Markers (TODO/FIXME/HACK/XXX): {}  Skipped binary: {}  Skipped oversized: {}  Skipped invalid UTF-8: {}\n\n",
        num(total_markers as u64),
        report.skipped_binary,
        report.skipped_large,
        report.skipped_invalid_utf8
    ));
    s.push_str(&format!(
        "{:<22} {:>7} {:>10} {:>10} {:>10} {:>10} {:>7}\n",
        "Language", "Files", "Code", "Comment", "Blank", "Lines", "Share"
    ));
    s.push_str(&"-".repeat(72));
    s.push('\n');
    for l in &langs {
        s.push_str(&format!(
            "{:<22} {:>7} {:>10} {:>10} {:>10} {:>10} {:>7}\n",
            l.name,
            num(l.files as u64),
            num(l.code as u64),
            num(l.comment as u64),
            num(l.blank as u64),
            num(l.lines as u64),
            pct(l.code as u64, code.max(1) as u64)
        ));
    }

    s.push_str("Test vs prod\n");
    s.push_str(&format!(
        "  Prod: {} files, {} code lines\n  Test: {} files, {} code lines ({:.1}%)\n\n",
        num(ratio.prod_files as u64),
        num(ratio.prod_code as u64),
        num(ratio.test_files as u64),
        num(ratio.test_code as u64),
        ratio.test_share_pct()
    ));
    {
        let gaps = crate::languages::test_gaps(files);
        if !gaps.prod_without_test.is_empty() || !gaps.tests_without_assert.is_empty() {
            s.push_str("Test gaps (static heuristic)\n");
            if !gaps.prod_without_test.is_empty() {
                s.push_str(&format!(
                    "  Production files without a paired test file ({}):\n",
                    num(gaps.prod_without_test.len() as u64)
                ));
                for p in gaps.prod_without_test.iter().take(10) {
                    s.push_str(&format!("    {p}\n"));
                }
            }
            if !gaps.tests_without_assert.is_empty() {
                s.push_str(&format!(
                    "  Test files without any assert/expect line ({}):\n",
                    num(gaps.tests_without_assert.len() as u64)
                ));
                for p in gaps.tests_without_assert.iter().take(10) {
                    s.push_str(&format!("    {p}\n"));
                }
            }
            s.push('\n');
        }
    }
    s.push_str("Functions\n");
    s.push_str(&format!(
        "  Total: {}  Avg: {:.1} lines  Median: {}  Max: {}  Over 50: {}  Over 100: {}\n",
        num(fns.total as u64),
        fns.avg_len,
        num(fns.median_len as u64),
        num(fns.max_len as u64),
        num(fns.over_50 as u64),
        num(fns.over_100 as u64)
    ));
    s.push_str(&format!(
        "  Complexity (est): avg {:.1}  Max: {}  Over 10: {}\n",
        fns.avg_complexity,
        num(fns.max_complexity as u64),
        num(fns.complex_over_10 as u64)
    ));
    s.push_str(&format!(
        "  Documented: {} of {}  Public/exported: {}\n",
        num(fns.documented as u64),
        num(fns.total as u64),
        num(fns.public_total as u64)
    ));
    for (file, name, line, len) in longest_functions(files, 10) {
        s.push_str(&format!(
            "    {len} lines  {file} ({name} at line {line})\n"
        ));
    }
    for (file, name, line, len, cx) in most_complex_functions(files, 5) {
        s.push_str(&format!(
            "    complexity {cx}  {len} lines  {file} ({name} at line {line})\n"
        ));
    }
    s.push_str(&format!(
        "\nHygiene (EOL/indent)\n  CRLF: {} files  LF: {}  Mixed: {}  Tab-indented: {}  Space-indented: {}\n\n",
        num(eol.crlf_files as u64),
        num(eol.lf_files as u64),
        num(eol.mixed_files as u64),
        num(eol.tab_files as u64),
        num(eol.space_files as u64)
    ));
    let lic = license_stats(files);
    s.push_str(&format!(
        "License headers: {} of {} files\n\n",
        num(lic.with_header as u64),
        num(lic.total as u64)
    ));
    {
        let gen = generated_files(files);
        if !gen.is_empty() {
            s.push_str(&format!(
                "Generated files ({}): {}\n",
                num(gen.len() as u64),
                gen.iter().take(10).cloned().collect::<Vec<_>>().join(", ")
            ));
        }
        let min = minified_files(files);
        if !min.is_empty() {
            s.push_str(&format!(
                "Minified-looking files ({}): {}\n",
                num(min.len() as u64),
                min.iter().take(10).cloned().collect::<Vec<_>>().join(", ")
            ));
        }
        let bom = bom_files(files);
        if !bom.is_empty() {
            s.push_str(&format!(
                "Files with UTF-8 BOM ({}): {}\n",
                num(bom.len() as u64),
                bom.iter().take(10).cloned().collect::<Vec<_>>().join(", ")
            ));
        }
        if !report.empty_dirs.is_empty() {
            s.push_str(&format!(
                "Empty directories ({}): {}\n",
                num(report.empty_dirs.len() as u64),
                report
                    .empty_dirs
                    .iter()
                    .take(10)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        let coll = case_collisions(files);
        if !coll.is_empty() {
            s.push_str(&format!(
                "Case-collision paths ({}):\n",
                num(coll.len() as u64)
            ));
            for (key, paths) in coll.iter().take(5) {
                s.push_str(&format!("    {key}: {}\n", paths.join(" | ")));
            }
        }
    }
    if !report.dependencies.is_empty() {
        s.push_str(&format!(
            "Dependencies ({})\n",
            num(report.dependencies.len() as u64)
        ));
        for (eco, deps) in dependencies_by_ecosystem(&report.dependencies) {
            let list: Vec<String> = deps
                .iter()
                .map(|d| format!("{} ({})", d.name, d.kind))
                .collect();
            s.push_str(&format!("  {eco}: {}\n", list.join(", ")));
        }
        let cross = dependency_crosscheck(files, &report.dependencies, &report.own_packages);
        if !cross.unused.is_empty() {
            s.push_str(&format!(
                "  Unused declared ({}; heuristic, may serve macros/build/types/CLIs/qualified paths):\n",
                num(cross.unused.len() as u64)
            ));
            for d in cross.unused.iter().take(10) {
                s.push_str(&format!("    {} {} ({})\n", d.ecosystem, d.name, d.kind));
            }
        }
        if !cross.missing.is_empty() {
            s.push_str(&format!(
                "  Imported but not declared ({}):\n",
                num(cross.missing.len() as u64)
            ));
            for d in cross.missing.iter().take(10) {
                s.push_str(&format!("    {} {}\n", d.ecosystem, d.name));
            }
        }
        s.push('\n');
    }

    if let Some(git) = &report.git {
        s.push_str("Git history\n");
        s.push_str(&format!(
            "  Commits: {} (last 30d {}, last 90d {})  Contributors: {}\n",
            num(git.commits as u64),
            num(git.recent_30d as u64),
            num(git.recent_90d as u64),
            num(git.contributors.len() as u64)
        ));
        let top: Vec<String> = git
            .contributors
            .iter()
            .take(10)
            .map(|(n, c)| format!("{n} ({c})"))
            .collect();
        s.push_str(&format!("  Top contributors: {}\n", top.join(", ")));
        let hotspots = git_hotspots(files, git, 10);
        if !hotspots.is_empty() {
            s.push_str("  Hotspots (churn x size)\n");
            for h in &hotspots {
                s.push_str(&format!(
                    "    {}  churn {} · {} commits · {} code lines · last {}\n",
                    h.path,
                    num(h.churn),
                    num(h.commits as u64),
                    num(h.code as u64),
                    fmt_time(std::time::UNIX_EPOCH + std::time::Duration::from_secs(h.last_ts))
                ));
            }
        }
        let oldest = crate::analysis::git::oldest_markers(git, 5);
        if !oldest.is_empty() {
            s.push_str("  Oldest markers (git blame)\n");
            for m in &oldest {
                s.push_str(&format!(
                    "    {}:{} {} · {} days · {} · {}\n",
                    m.path,
                    m.line,
                    m.marker,
                    num(m.age_days),
                    m.author,
                    m.date
                ));
            }
        }
        let ownership = crate::analysis::git::ownership_by_dir(files, git);
        if !ownership.is_empty() {
            s.push_str("  Ownership by directory (bus factor 50%)\n");
            for o in ownership.iter().take(5) {
                s.push_str(&format!(
                    "    {}: {} commits, top {} ({:.0}%), bus factor {}\n",
                    o.dir,
                    num(o.commits as u64),
                    o.top_author,
                    o.top_share_pct,
                    num(o.bus_factor_50 as u64)
                ));
            }
        }
        if !git.daily.is_empty() {
            s.push_str("  Daily activity (latest 14 active days, UTC):\n");
            for d in git.daily.iter().rev().take(14) {
                let net = if d.net() >= 0 {
                    format!("+{}", num(d.net() as u64))
                } else {
                    format!("-{}", num(d.net().unsigned_abs()))
                };
                s.push_str(&format!(
                    "    {}  +{} -{}  net {}  {} commits  {} files  {} authors  new-file +{}\n",
                    d.date,
                    num(d.additions),
                    num(d.deletions),
                    net,
                    num(d.commits as u64),
                    num(d.files as u64),
                    num(d.authors as u64),
                    num(d.new_file_additions)
                ));
            }
        }
        s.push('\n');
    }
    let pairs = clone_pairs(files, 10);
    if !pairs.is_empty() {
        s.push_str("Clone blocks\n");
        for p in &pairs {
            s.push_str(&format!(
                "  {} <-> {}: {} shared blocks (~{} lines duplicated, {:.0}% containment)\n",
                p.file_a, p.file_b, p.shared_shingles, p.est_lines, p.containment_pct
            ));
        }
        s.push('\n');
    }
    {
        let type1_keys: std::collections::HashSet<(String, String)> = pairs
            .iter()
            .map(|p| (p.file_a.clone(), p.file_b.clone()))
            .collect();
        let type2_only: Vec<_> = clone_pairs_type2(files, 10)
            .into_iter()
            .filter(|p| !type1_keys.contains(&(p.file_a.clone(), p.file_b.clone())))
            .collect();
        if !type2_only.is_empty() {
            s.push_str("Clone blocks (renamed identifiers, type-2)\n");
            for p in &type2_only {
                s.push_str(&format!(
                    "  {} <-> {}: {} shared blocks (~{} lines duplicated, {:.0}% containment)\n",
                    p.file_a, p.file_b, p.shared_shingles, p.est_lines, p.containment_pct
                ));
            }
            s.push('\n');
        }
    }

    {
        let graph = build_graph(files);
        if graph.has_imports() {
            s.push_str("Imports & coupling\n");
            s.push_str(&format!(
                "  Internal edges: {}  External imports: {} ({} unique specs)\n",
                num(graph.internal_count() as u64),
                num(graph.external_count() as u64),
                num(graph.external_specs(usize::MAX).len() as u64)
            ));
            s.push_str("  Supported languages: Rust, Python, JavaScript, TypeScript, Go, Java, C#, C, C++ (#include with quotes only)\n");
            for (path, count) in graph.fan_in(5) {
                s.push_str(&format!("    fan-in {count}  {path}\n"));
            }
            for (path, count) in graph.fan_out(5) {
                s.push_str(&format!("    fan-out {count}  {path}\n"));
            }
            for (a, b, count) in graph.top_pairs(5) {
                s.push_str(&format!("    pair {count}x  {a} -> {b}\n"));
            }
            if !graph.cycles.is_empty() {
                s.push_str(&format!("  Cycles: {}\n", num(graph.cycles.len() as u64)));
                for cycle in &graph.cycles {
                    let mut shown = cycle.clone();
                    if let Some(first) = cycle.first().cloned() {
                        shown.push(first);
                    }
                    s.push_str(&format!("    cycle: {}\n", shown.join(" -> ")));
                }
            } else {
                s.push_str("  Cycles: 0\n");
            }
            s.push_str(&format!(
                "  Packages: {} (intra {} edges, inter {} edges, inter ratio {:.1}%)\n",
                num(graph.packages.len() as u64),
                num(graph.intra_edges as u64),
                num(graph.inter_edges as u64),
                graph.inter_ratio() * 100.0
            ));
            for p in graph.packages.iter().take(10) {
                s.push_str(&format!(
                    "    pkg {}: {} files, intra {}, out {}, in {}, Ca {}, Ce {}, instability {:.2}\n",
                    p.name,
                    num(p.files as u64),
                    num(p.intra as u64),
                    num(p.inter_out as u64),
                    num(p.inter_in as u64),
                    num(p.ca as u64),
                    num(p.ce as u64),
                    p.instability()
                ));
            }
            for (a, b, count) in graph.package_pairs(5) {
                s.push_str(&format!("    pkg-pair {count}x  {a} -> {b}\n"));
            }
            if !graph.package_cycles.is_empty() {
                s.push_str(&format!(
                    "  Package cycles: {}\n",
                    num(graph.package_cycles.len() as u64)
                ));
                for cycle in &graph.package_cycles {
                    let mut shown = cycle.clone();
                    if let Some(first) = cycle.first().cloned() {
                        shown.push(first);
                    }
                    s.push_str(&format!("    pkg-cycle: {}\n", shown.join(" -> ")));
                }
            }
            s.push('\n');
        }
    }

    if let Some(d) = diff {
        s.push_str(&format!("Diff vs baseline ({})\n", d.baseline_root));
        let line = |label: &str, m: crate::analysis::diff::MetricDelta| -> String {
            format!(
                "  {:<20} {:>10} -> {:>10} ({:+})\n",
                label,
                num(m.baseline as u64),
                num(m.current as u64),
                m.delta()
            )
        };
        s.push_str(&line("Files", d.files));
        s.push_str(&line("Code lines", d.code));
        s.push_str(&line("Total lines", d.lines));
        s.push_str(&line("Markers (total)", d.markers_total));
        for (label, m) in ["TODO", "FIXME", "HACK", "XXX"]
            .iter()
            .zip(d.markers.iter())
        {
            s.push_str(&line(label, *m));
        }
        s.push_str(&line("Clone pairs", d.clones));
        s.push_str(&line("File cycles", d.file_cycles));
        s.push_str(&line("Package cycles", d.package_cycles));
        s.push_str(&line("Max file code", d.max_file_code));
        s.push_str(&line("Max function len", d.max_function_len));
        let lang_deltas: Vec<_> = d.languages.iter().filter(|l| l.delta_code() != 0).collect();
        if !lang_deltas.is_empty() {
            s.push_str("  Language code deltas\n");
            for l in lang_deltas.iter().take(10) {
                s.push_str(&format!("    {} {:+}\n", l.name, l.delta_code()));
            }
        }
        if !d.hotspots.is_empty() {
            s.push_str("  Hotspot churn vs baseline\n");
            for h in d.hotspots.iter().take(5) {
                s.push_str(&format!(
                    "    {} churn {} -> {} ({:+}){}\n",
                    h.path,
                    num(h.baseline as u64),
                    num(h.current as u64),
                    h.delta(),
                    if h.is_new { " (new)" } else { "" }
                ));
            }
        }
        s.push('\n');
    }

    let mut largest: Vec<_> = files.iter().collect();
    largest.sort_by_key(|f| std::cmp::Reverse(f.bytes));
    s.push_str("\nLargest files:");
    s.push('\n');
    for f in largest.iter().take(10) {
        s.push_str(&format!("  {:>10}  {}\n", human_bytes(f.bytes), f.rel_path));
    }

    let dups = duplicates(files);
    if !dups.is_empty() {
        s.push_str("\nDuplicate groups:");
        s.push('\n');
        for (size, group, wasted) in dups.iter().take(10) {
            s.push_str(&format!(
                "  {} copies x {} (wasted {}): {}\n",
                group.len(),
                human_bytes(*size),
                human_bytes(*wasted),
                group.join(", ")
            ));
        }
    }
    s
}
