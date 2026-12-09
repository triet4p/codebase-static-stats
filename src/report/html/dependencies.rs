//! Dependencies tab: manifest inventory plus the declared-vs-imported
//! cross-check (extracted from `sections` to keep that file focused).

use super::sections::{card, table, Ctx};
use crate::analysis::aggregate::dependencies_by_ecosystem;
use crate::format::{html_escape as esc, num};

pub fn dependencies(ctx: &Ctx) -> String {
    let mut s = String::from("<h2 class=\"dws-section-title\">Dependencies</h2><p class=\"panel-desc\">Parsed from manifests found in the tree: Cargo.toml, package.json, go.mod, requirements.txt, pyproject.toml. Versions are not recorded.</p>");
    let cross = crate::analysis::aggregate::dependency_crosscheck(
        ctx.files(),
        &ctx.report.dependencies,
        &ctx.report.own_packages,
    );
    if ctx.report.dependencies.is_empty() && cross.missing.is_empty() {
        s.push_str("<div class=\"dws-status\">No supported manifests or dependencies detected in the scanned files.</div>");
        return s;
    }
    let groups = dependencies_by_ecosystem(&ctx.report.dependencies);
    for (eco, deps) in &groups {
        let rows: Vec<Vec<String>> = deps
            .iter()
            .map(|d| {
                vec![
                    format!("<span class=\"mono\">{}</span>", esc(&d.name)),
                    format!("<span class=\"dws-pill\">{}</span>", esc(&d.kind)),
                ]
            })
            .collect();
        s.push_str(&card(
            &format!("{} ({})", esc(eco), num(deps.len() as u64)),
            "Declared dependencies of this ecosystem.",
            table(&["Package", "Kind"], &rows),
        ));
        s.push_str("<div style=\"height:16px\"></div>");
    }
    let cross_inner = if cross.unused.is_empty() && cross.missing.is_empty() {
        "<div class=\"dws-status dws-status--success\">Every declared dependency has a matching external import, and every external import is declared (checked for cargo, npm, pip and go only).</div>".to_string()
    } else {
        let mut h = String::new();
        if !cross.unused.is_empty() {
            let rows: Vec<Vec<String>> = cross
                .unused
                .iter()
                .map(|d| {
                    vec![
                        esc(&d.ecosystem),
                        format!("<span class=\"mono\">{}</span>", esc(&d.name)),
                        format!("<span class=\"dws-pill\">{}</span>", esc(&d.kind)),
                    ]
                })
                .collect();
            h.push_str(&table(
                &["Ecosystem", "Declared, no import found", "Kind"],
                &rows,
            ));
        }
        if !cross.missing.is_empty() {
            let rows: Vec<Vec<String>> = cross
                .missing
                .iter()
                .map(|d| {
                    vec![
                        esc(&d.ecosystem),
                        format!("<span class=\"mono\">{}</span>", esc(&d.name)),
                    ]
                })
                .collect();
            h.push_str(&table(&["Ecosystem", "Imported, not declared"], &rows));
        }
        h
    };
    s.push_str(&card(
        "Declared vs imported",
        "Heuristic cross-check for cargo, npm, pip and go: a declared dependency may be used by macros, build scripts, types, CLIs or qualified crate paths without a direct import. Imports of the project's own packages are skipped.",
        cross_inner,
    ));
    s
}
