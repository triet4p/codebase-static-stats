//! Import coupling card for the Structure tab (extracted from
//! `sections` to keep that file focused on tab assembly).

use super::sections::{card, file_cell, table, Ctx};
use crate::format::{html_escape as esc, num};

pub fn import_coupling_card(ctx: &Ctx) -> String {
    let mut s = String::new();
    let graph = crate::analysis::imports::build_graph(ctx.files());
    let inner = if !graph.has_imports() {
        "<div class=\"dws-status\">No imports extracted. Supported languages: Rust, Python, JavaScript, TypeScript, Go, Java, C#, C, C++ (quoted #include only).</div>".to_string()
    } else {
        let mut inner = String::new();
        if graph.cycles.is_empty() {
            inner.push_str("<div class=\"dws-status dws-status--success\">No dependency cycles detected.</div>");
        } else {
            let items: Vec<String> = graph
                .cycles
                .iter()
                .map(|cycle| {
                    let mut shown = cycle.clone();
                    if let Some(first) = cycle.first().cloned() {
                        shown.push(first);
                    }
                    format!("<li class=\"mono\">{}</li>", esc(&shown.join(" -> ")))
                })
                .collect();
            inner.push_str(&format!(
                    "<div class=\"dws-status dws-status--error\"><b>{} dependency cycle(s) found</b><ul>{}</ul></div>",
                    num(graph.cycles.len() as u64),
                    items.join("")
                ));
        }
        let fan_rows = |data: Vec<(String, u32)>| -> Vec<Vec<String>> {
            data.iter()
                .map(|(path, count)| vec![file_cell(path), num(*count as u64)])
                .collect()
        };
        inner.push_str("<h4 class=\"dws-subsection-title\">Most depended-on files (fan-in)</h4>");
        inner.push_str(&table(
            &["File", "Inbound edges"],
            &fan_rows(graph.fan_in(ctx.top_n)),
        ));
        inner.push_str(
            "<h4 class=\"dws-subsection-title\">Files depending on the most others (fan-out)</h4>",
        );
        inner.push_str(&table(
            &["File", "Outbound edges"],
            &fan_rows(graph.fan_out(ctx.top_n)),
        ));
        let pair_rows: Vec<Vec<String>> = graph
            .top_pairs(ctx.top_n)
            .iter()
            .map(|(a, b, count)| vec![file_cell(a), file_cell(b), num(*count as u64)])
            .collect();
        inner.push_str("<h4 class=\"dws-subsection-title\">Strongest coupling pairs</h4>");
        inner.push_str(&table(&["From", "To", "Edges"], &pair_rows));
        inner
    };
    s.push_str(&card(
            "Import coupling",
            "Internal edges resolve to scanned files; unresolved specs count as external. Supported: Rust, Python, JavaScript, TypeScript, Go, Java, C#, C, C++.",
            inner,
        ));
    s
}
