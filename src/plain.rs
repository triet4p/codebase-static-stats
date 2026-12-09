//! Terminal (text) and JSON reports — same aggregates as the HTML report.

use crate::format::{human_bytes, json_escape as jesc, num, pct};
use crate::scan::{by_language, duplicates, totals, ScanReport, MARKERS};

pub fn render_text(report: &ScanReport) -> String {
    let files = &report.files;
    let (lines, code, blank, comment, bytes) = totals(files);
    let langs = by_language(files);
    let total_markers: u32 = files.iter().map(|f| f.marker_total()).sum();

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
        "Markers (TODO/FIXME/HACK/XXX): {}  Skipped binary: {}  Skipped oversized: {}\n\n",
        num(total_markers as u64),
        report.skipped_binary,
        report.skipped_large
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

    let mut largest: Vec<_> = files.iter().collect();
    largest.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    s.push_str("\nLargest files:\n");
    for f in largest.iter().take(10) {
        s.push_str(&format!("  {:>10}  {}\n", human_bytes(f.bytes), f.rel_path));
    }

    let dups = duplicates(files);
    if !dups.is_empty() {
        s.push_str("\nDuplicate groups:\n");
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

pub fn render_json(report: &ScanReport, top_n: usize) -> String {
    let files = &report.files;
    let (lines, code, blank, comment, bytes) = totals(files);
    let langs = by_language(files);
    let marker_totals: Vec<u32> = MARKERS
        .iter()
        .enumerate()
        .map(|(i, _)| files.iter().map(|f| f.markers[i]).sum())
        .collect();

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
            "    {{\"name\": \"{}\", \"files\": {}, \"lines\": {}, \"code\": {}, \"blank\": {}, \"comment\": {}, \"bytes\": {}, \"markers\": {}}}",
            jesc(&l.name), l.files, l.lines, l.code, l.blank, l.comment, l.bytes, l.markers
        ));
    }
    s.push_str("\n  ],\n");

    let mut largest: Vec<_> = files.iter().collect();
    largest.sort_by(|a, b| b.bytes.cmp(&a.bytes));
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
