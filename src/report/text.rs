//! Plain-text report for stdout.

use crate::analysis::aggregate::{
    by_language, dependencies_by_ecosystem, duplicates, eol_stats, function_stats, git_hotspots,
    longest_functions, test_ratio, totals,
};
use crate::analysis::clones::clone_pairs;
use crate::analysis::imports::build_graph;
use crate::collect::ScanReport;
use crate::format::{fmt_time, human_bytes, num, pct};

pub fn render_text(report: &ScanReport) -> String {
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
    for (file, name, line, len) in longest_functions(files, 10) {
        s.push_str(&format!(
            "    {len} lines  {file} ({name} at line {line})\n"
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
            s.push('\n');
        }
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
