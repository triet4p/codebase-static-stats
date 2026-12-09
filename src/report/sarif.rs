//! SARIF 2.1.0 report: static findings (markers, empty/large files,
//! complex functions, import cycles) for code-scanning ingestion.
//! Hand-escaped JSON like the JSON report — no serde dependency.

use crate::analysis::aggregate::most_complex_functions;
use crate::analysis::imports::build_graph;
use crate::collect::{ScanReport, MARKERS};
use crate::format::json_escape as jesc;

fn rule(id: &str, short: &str, full: &str) -> String {
    format!(
        "{{\"id\": \"{}\", \"shortDescription\": {{\"text\": \"{}\"}}, \"fullDescription\": {{\"text\": \"{}\"}}, \"defaultConfiguration\": {{\"level\": \"warning\"}}}}",
        jesc(id),
        jesc(short),
        jesc(full)
    )
}

/// Rules + results for one report; `uri_prefix` (repo label in
/// multi-repo runs) is prepended to every artifact URI.
pub(crate) fn sarif_parts(
    report: &ScanReport,
    top_n: usize,
    uri_prefix: &str,
) -> (Vec<String>, Vec<String>) {
    let files = &report.files;
    let graph = build_graph(files);
    let mut rules: Vec<String> = MARKERS
        .iter()
        .map(|m| {
            rule(
                &format!("{}-marker", m.to_ascii_lowercase()),
                &format!("{m} marker"),
                &format!("A {m} marker comment was found in this file."),
            )
        })
        .collect();
    rules.push(rule(
        "empty-file",
        "Empty file",
        "This file is empty (0 bytes).",
    ));
    rules.push(rule(
        "large-file",
        "Large file",
        "This file has at least 1000 code lines.",
    ));
    rules.push(rule(
        "complex-function",
        "Complex function",
        "This function's estimated complexity exceeds 10 (1 + branch tokens).",
    ));
    rules.push(rule(
        "import-cycle",
        "Import cycle",
        "These files form a dependency cycle in the import graph.",
    ));

    let mut results: Vec<String> = Vec::new();
    let mut push_result = |rule_id: &str,
                           message: String,
                           path: Option<&str>,
                           line: Option<u32>| {
        let disp_path: Option<String> = path.map(|p| {
            if uri_prefix.is_empty() {
                p.to_string()
            } else {
                format!("{uri_prefix}/{p}")
            }
        });
        let path = disp_path.as_deref();
        let location = match (path, line) {
            (Some(p), Some(l)) => format!(
                "{{\"physicalLocation\": {{\"artifactLocation\": {{\"uri\": \"{}\"}}, \"region\": {{\"startLine\": {}}}}}}}",
                jesc(p),
                l
            ),
            (Some(p), None) => format!(
                "{{\"physicalLocation\": {{\"artifactLocation\": {{\"uri\": \"{}\"}}}}}}",
                jesc(p)
            ),
            _ => "{\"physicalLocation\": {}}".to_string(),
        };
        results.push(format!(
            "{{\"ruleId\": \"{}\", \"level\": \"warning\", \"message\": {{\"text\": \"{}\"}}, \"locations\": [{}]}}",
            jesc(rule_id),
            jesc(&message),
            location
        ));
    };

    for f in files {
        for (i, name) in MARKERS.iter().enumerate() {
            if f.markers[i] > 0 {
                push_result(
                    &format!("{}-marker", name.to_ascii_lowercase()),
                    format!("{} {name} marker(s) in this file", f.markers[i]),
                    Some(&f.rel_path),
                    None,
                );
            }
        }
        if f.is_empty() {
            push_result(
                "empty-file",
                "File is empty (0 bytes)".to_string(),
                Some(&f.rel_path),
                None,
            );
        }
        if f.code >= 1000 {
            push_result(
                "large-file",
                format!("File has {} code lines (threshold 1000)", f.code),
                Some(&f.rel_path),
                None,
            );
        }
    }
    for (file, name, line, len, cx) in most_complex_functions(files, top_n) {
        if cx > 10 {
            push_result(
                "complex-function",
                format!("Function {name} has estimated complexity {cx} ({len} lines)"),
                Some(&file),
                Some(line),
            );
        }
    }
    for cycle in &graph.cycles {
        if let Some(first) = cycle.first() {
            let mut shown = cycle.clone();
            shown.push(first.clone());
            push_result(
                "import-cycle",
                format!("Import cycle: {}", shown.join(" -> ")),
                Some(first),
                None,
            );
        }
    }

    (rules, results)
}

pub fn render_sarif(report: &ScanReport, top_n: usize) -> String {
    let (rules, results) = sarif_parts(report, top_n, "");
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
