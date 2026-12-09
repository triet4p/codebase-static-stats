//! Multi-repo reports: one run over several repos/folders.
//!
//! Each repo keeps its full single-repo report (embedded in JSON,
//! appended in text/Markdown, flattened with a `repo` column in CSV,
//! URI-prefixed in SARIF); combined totals/languages come from the
//! merged file list in `collect::merged_report`.

use super::{csv, json, md, sarif, text};
use crate::analysis::aggregate::{by_language, totals};
use crate::collect::{merged_report, MultiReport, MARKERS};
use crate::format::{human_bytes, json_escape as jesc, num};

fn repo_totals(multi: &MultiReport) -> (usize, u32, u32, u32, u32, u64) {
    let merged = merged_report(multi);
    let (lines, code, blank, comment, bytes) = totals(&merged.files);
    (merged.files.len(), lines, code, blank, comment, bytes)
}

pub fn render_text_multi(multi: &MultiReport) -> String {
    let (files, lines, code, blank, comment, bytes) = repo_totals(multi);
    let mut s = format!(
        "Codebase stats ({} repositories, {} failed)\n",
        multi.repos.len(),
        multi.failures.len()
    );
    s.push_str(&format!(
        "Combined: {} files  Code: {}  Comment: {}  Blank: {}  Total: {}  Size: {}\n\n",
        num(files as u64),
        num(code as u64),
        num(comment as u64),
        num(blank as u64),
        num(lines as u64),
        human_bytes(bytes)
    ));
    s.push_str("Repos scanned\n");
    for repo in &multi.repos {
        let (_, rcode, _, _, _) = totals(&repo.report.files);
        s.push_str(&format!(
            "  {} ({}) — {} files, {} code lines\n",
            repo.label,
            repo.source,
            num(repo.report.files.len() as u64),
            num(rcode as u64)
        ));
    }
    for f in &multi.failures {
        s.push_str(&format!(
            "  {} ({}): FAILED — {}\n",
            f.label, f.source, f.error
        ));
    }
    for repo in &multi.repos {
        s.push_str(&format!("\n=== {} ({}) ===\n", repo.label, repo.source));
        s.push_str(&text::render_text(&repo.report, None));
    }
    s
}

pub fn render_json_multi(multi: &MultiReport, top_n: usize) -> String {
    let merged = merged_report(multi);
    let (lines, code, blank, comment, bytes) = totals(&merged.files);
    let mut marker_counts = [0u32; MARKERS.len()];
    for f in &merged.files {
        for (i, m) in f.markers.iter().enumerate() {
            marker_counts[i] += m;
        }
    }
    let markers: Vec<String> = MARKERS
        .iter()
        .zip(&marker_counts)
        .map(|(name, c)| format!("\"{}\": {}", name.to_ascii_lowercase(), c))
        .collect();
    let mut s = String::from("{\n");
    s.push_str(&format!(
        "  \"repo_count\": {}, \"failure_count\": {},\n",
        multi.repos.len(),
        multi.failures.len()
    ));
    s.push_str(&format!(
        "  \"totals\": {{\"files\": {}, \"lines\": {}, \"code\": {}, \"comment\": {}, \"blank\": {}, \"bytes\": {}, \"markers\": {{{}}}, \"skipped_binary\": {}, \"skipped_large\": {}, \"skipped_invalid_utf8\": {}}},\n",
        merged.files.len(),
        lines,
        code,
        comment,
        blank,
        bytes,
        markers.join(", "),
        merged.skipped_binary,
        merged.skipped_large,
        merged.skipped_invalid_utf8
    ));
    s.push_str("  \"repos\": [\n");
    for (i, repo) in multi.repos.iter().enumerate() {
        if i > 0 {
            s.push_str(",\n");
        }
        let inner = json::render_json(&repo.report, top_n, None);
        s.push_str(&format!(
            "    {{\"label\": \"{}\", \"source\": \"{}\", \"stats\": {}}}",
            jesc(&repo.label),
            jesc(&repo.source),
            inner.trim_end()
        ));
    }
    s.push_str("\n  ],\n");
    s.push_str("  \"failures\": [");
    for (i, f) in multi.failures.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!(
            "{{\"label\": \"{}\", \"source\": \"{}\", \"error\": \"{}\"}}",
            jesc(&f.label),
            jesc(&f.source),
            jesc(&f.error)
        ));
    }
    s.push_str("]\n}\n");
    s
}

fn md_cell(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ")
}

pub fn render_md_multi(multi: &MultiReport, top_n: usize) -> String {
    let merged = merged_report(multi);
    let (lines, code, blank, comment, bytes) = totals(&merged.files);
    let mut s = String::from("# Codebase stats — multiple repositories\n\n");
    s.push_str(&format!(
        "_{} repositories scanned, {} failed (static analysis; full detail per repo below)._\n\n",
        multi.repos.len(),
        multi.failures.len()
    ));
    s.push_str("## Combined totals\n\n");
    s.push_str("| Metric | Value |\n|---|---|\n");
    s.push_str(&format!("| Files | {} |\n", num(merged.files.len() as u64)));
    s.push_str(&format!("| Code lines | {} |\n", num(code as u64)));
    s.push_str(&format!("| Comment lines | {} |\n", num(comment as u64)));
    s.push_str(&format!("| Blank lines | {} |\n", num(blank as u64)));
    s.push_str(&format!("| Total lines | {} |\n", num(lines as u64)));
    s.push_str(&format!("| Size | {} |\n\n", human_bytes(bytes)));

    s.push_str("## Repositories\n\n");
    s.push_str("| Repo | Source | Files | Code lines | Size |\n|---|---|---|---|---|\n");
    for repo in &multi.repos {
        let (_, rcode, _, _, rbytes) = totals(&repo.report.files);
        s.push_str(&format!(
            "| {} | {} | {} | {} | {} |\n",
            md_cell(&repo.label),
            md_cell(&repo.source),
            num(repo.report.files.len() as u64),
            num(rcode as u64),
            human_bytes(rbytes)
        ));
    }
    for f in &multi.failures {
        s.push_str(&format!(
            "| {} | {} | FAILED | {} | |\n",
            md_cell(&f.label),
            md_cell(&f.source),
            md_cell(&f.error)
        ));
    }
    s.push('\n');

    s.push_str("## Languages (all repositories)\n\n");
    s.push_str("| Language | Files | Code lines | Total lines |\n|---|---|---|---|\n");
    for l in by_language(&merged.files) {
        s.push_str(&format!(
            "| {} | {} | {} | {} |\n",
            md_cell(&l.name),
            num(l.files as u64),
            num(l.code as u64),
            num(l.lines as u64)
        ));
    }
    s.push('\n');

    for repo in &multi.repos {
        s.push_str(&format!(
            "## {} ({})\n\n",
            md_cell(&repo.label),
            md_cell(&repo.source)
        ));
        let body = md::render_md(&repo.report, top_n, None);
        // Drop the per-repo H1 title line; keep the rest under our heading.
        let rest = body.split_once('\n').map(|(_, r)| r).unwrap_or(&body);
        s.push_str(rest.trim_start_matches('\n'));
        s.push_str("\n\n");
    }
    s
}

pub fn render_csv_multi(multi: &MultiReport) -> String {
    let mut s = String::from(
        "repo,path,language,extension,top_dir,bytes,lines,code,comment,blank,markers,is_test,is_generated,is_minified,has_bom,has_license,functions,long_lines,modified\n",
    );
    for repo in &multi.repos {
        let body = csv::render_csv(&repo.report);
        let label = csv::cell(&repo.label);
        for line in body.lines().skip(1) {
            s.push_str(&format!("{label},{line}\n"));
        }
    }
    s
}

pub fn render_sarif_multi(multi: &MultiReport, top_n: usize) -> String {
    let mut rules: Vec<String> = Vec::new();
    let mut results: Vec<String> = Vec::new();
    for repo in &multi.repos {
        let (r, res) = sarif::sarif_parts(&repo.report, top_n, &repo.label);
        if rules.is_empty() {
            rules = r;
        }
        results.extend(res);
    }
    let mut s = String::from("{\n");
    s.push_str("  \"$schema\": \"https://json.schemastore.org/sarif-2.1.0.json\",\n");
    s.push_str("  \"version\": \"2.1.0\",\n");
    s.push_str("  \"runs\": [{\n");
    s.push_str(&format!(
        "    \"tool\": {{\"driver\": {{\"name\": \"codebase-stats\", \"version\": \"{}\", \"rules\": [{}]}}}},\n",
        jesc(env!("CARGO_PKG_VERSION")),
        rules.join(",")
    ));
    s.push_str("    \"results\": [");
    s.push_str(&results.join(","));
    s.push_str("]\n  }]\n}\n");
    s
}
