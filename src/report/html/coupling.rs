//! Import coupling card for the Structure tab (extracted from
//! `sections` to keep that file focused on tab assembly).

use super::sections::{card, file_cell, table, Ctx};
use crate::format::{html_escape as esc, num};

fn pkg_cell(name: &str) -> String {
    format!("<span class=\"mono\">{}</span>", esc(name))
}

fn package_block(ctx: &Ctx, graph: &crate::analysis::imports::ImportGraph) -> String {
    let mut s = String::new();
    s.push_str("<h4 class=\"dws-subsection-title\">Package coupling</h4>");
    s.push_str(&format!(
        "<p class=\"dws-meta\">Package = nearest ancestor directory with a manifest (Cargo.toml, package.json, go.mod, pyproject.toml), else the top-level directory. Internal edges: {} (intra-package {}, inter-package {}, inter ratio {:.1}%%; external imports excluded). Ca = distinct packages depending on this one; Ce = distinct packages this one depends on; instability = Ce / (Ca + Ce).</p>",
        num((graph.intra_edges + graph.inter_edges) as u64),
        num(graph.intra_edges as u64),
        num(graph.inter_edges as u64),
        graph.inter_ratio() * 100.0
    ));
    if graph.package_cycles.is_empty() {
        s.push_str("<div class=\"dws-status dws-status--success\">No package dependency cycles detected.</div>");
    } else {
        let items: Vec<String> = graph
            .package_cycles
            .iter()
            .map(|cycle| {
                let mut shown = cycle.clone();
                if let Some(first) = cycle.first().cloned() {
                    shown.push(first);
                }
                format!("<li class=\"mono\">{}</li>", esc(&shown.join(" -> ")))
            })
            .collect();
        s.push_str(&format!(
            "<div class=\"dws-status dws-status--error\"><b>{} package dependency cycle(s) found</b><ul>{}</ul></div>",
            num(graph.package_cycles.len() as u64),
            items.join("")
        ));
    }
    let rows: Vec<Vec<String>> = graph
        .packages
        .iter()
        .map(|p| {
            vec![
                pkg_cell(&p.name),
                num(p.files as u64),
                num(p.intra as u64),
                num(p.inter_out as u64),
                num(p.inter_in as u64),
                num(p.ca as u64),
                num(p.ce as u64),
                format!("{:.2}", p.instability()),
            ]
        })
        .collect();
    s.push_str(&table(
        &[
            "Package",
            "Files",
            "Intra",
            "Inter out",
            "Inter in",
            "Ca",
            "Ce",
            "Instability",
        ],
        &rows,
    ));
    if graph.inter_edges > 0 {
        let pair_rows: Vec<Vec<String>> = graph
            .package_pairs(ctx.top_n)
            .iter()
            .map(|(a, b, c)| vec![pkg_cell(a), pkg_cell(b), num(*c as u64)])
            .collect();
        s.push_str("<h4 class=\"dws-subsection-title\">Strongest cross-package pairs</h4>");
        s.push_str(&table(&["From package", "To package", "Edges"], &pair_rows));
    }
    let bidi = graph.bidirectional_package_pairs();
    if !bidi.is_empty() {
        let rows: Vec<Vec<String>> = bidi
            .iter()
            .take(10)
            .map(|(a, b, ab, ba)| vec![pkg_cell(a), pkg_cell(b), num(*ab as u64), num(*ba as u64)])
            .collect();
        s.push_str("<h4 class=\"dws-subsection-title\">Packages depending on each other</h4>");
        s.push_str(&table(&["Package A", "Package B", "A → B", "B → A"], &rows));
    }
    if graph.packages.len() >= 2 && graph.packages.len() <= 10 {
        let mut names: Vec<String> = graph.packages.iter().map(|p| p.name.clone()).collect();
        names.sort();
        let counts: std::collections::HashMap<(&str, &str), u32> = graph
            .package_matrix
            .iter()
            .map(|(a, b, c)| ((a.as_str(), b.as_str()), *c))
            .collect();
        let mut headers: Vec<&str> = vec![""];
        headers.extend(names.iter().map(|n| n.as_str()));
        let rows: Vec<Vec<String>> = names
            .iter()
            .map(|a| {
                let mut row = vec![pkg_cell(a)];
                for b in &names {
                    let c = counts.get(&(a.as_str(), b.as_str())).copied().unwrap_or(0);
                    row.push(if a == b {
                        format!("<b>{}</b>", num(c as u64))
                    } else {
                        num(c as u64)
                    });
                }
                row
            })
            .collect();
        s.push_str("<h4 class=\"dws-subsection-title\">Package dependency matrix (diagonal = intra-package)</h4>");
        s.push_str(&table(&headers, &rows));
    }
    s
}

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
        inner.push_str(&package_block(ctx, &graph));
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
            "Internal edges resolve to scanned files; unresolved specs count as external. Package coupling groups those edges by manifest/top-level package. Supported: Rust, Python, JavaScript, TypeScript, Go, Java, C#, C, C++.",
            inner,
        ));
    s
}
