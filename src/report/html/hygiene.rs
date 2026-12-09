//! Extended hygiene card for the Hygiene tab: generated/minified
//! files, BOM files, empty directories and case-collision paths.

use super::sections::{card, file_cell, table, Ctx};
use crate::analysis::aggregate::{bom_files, case_collisions, generated_files, minified_files};
use crate::format::{html_escape as esc, num};

fn list_section(title: &str, items: &[String], top_n: usize) -> String {
    if items.is_empty() {
        return format!("<p class=\"dws-meta\">{title}: none</p>");
    }
    let rows: Vec<Vec<String>> = items
        .iter()
        .take(top_n)
        .map(|p| vec![file_cell(p)])
        .collect();
    format!(
        "<h4 class=\"dws-subsection-title\">{} ({})</h4>",
        esc(title),
        num(items.len() as u64)
    ) + &table(&["File"], &rows)
}

pub fn hygiene_extended_card(ctx: &Ctx) -> String {
    let files = ctx.files();
    let generated = generated_files(files);
    let minified = minified_files(files);
    let bom = bom_files(files);
    let collisions = case_collisions(files);
    let empty = &ctx.report.empty_dirs;
    let mut inner = String::new();
    inner.push_str(&list_section(
        "Generated files (header-marked)",
        &generated,
        ctx.top_n,
    ));
    inner.push_str(&list_section(
        "Minified-looking files",
        &minified,
        ctx.top_n,
    ));
    inner.push_str(&list_section("Files with UTF-8 BOM", &bom, ctx.top_n));
    inner.push_str(&list_section("Empty directories", empty, ctx.top_n));
    if collisions.is_empty() {
        inner.push_str("<p class=\"dws-meta\">Case-collision paths: none</p>");
    } else {
        let rows: Vec<Vec<String>> = collisions
            .iter()
            .take(ctx.top_n)
            .map(|(key, paths)| {
                vec![
                    format!("<span class=\"mono\">{}</span>", esc(key)),
                    paths
                        .iter()
                        .map(|p| file_cell(p))
                        .collect::<Vec<_>>()
                        .join("<br>"),
                ]
            })
            .collect();
        inner.push_str(&format!(
            "<h4 class=\"dws-subsection-title\">Case-collision paths ({})</h4>",
            num(collisions.len() as u64)
        ));
        inner.push_str(&table(&["Lowercased path", "Actual paths"], &rows));
    }
    card(
        "Generated, minified, BOM & collisions",
        "Generated = header says so in the first lines; minified = long lines with high average length; case collisions differ only by letter case and clash on case-insensitive filesystems.",
        inner,
    )
}
