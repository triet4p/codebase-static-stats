//! Multi-repo HTML shell: one document, a combined overview tab,
//! then the full standard tab set per repository (ids prefixed
//! `r{index}-`). Reuses `sections_for` per repo so every single-repo
//! signal (coupling, clones, git history, dependencies) stays
//! computed within its own repo.

use super::sections::{card, table, Ctx};
use super::{icon, sections_for, theme, JS};
use crate::analysis::aggregate::totals;
use crate::collect::{merged_report, MultiReport};
use crate::format::{fmt_time, html_escape as esc, human_bytes, num};

fn combined_overview(multi: &MultiReport, top_n: usize) -> String {
    let merged = merged_report(multi);
    let ctx = Ctx::new(&merged, top_n, None);
    let mut s = String::from(
        "<h2 class=\"dws-section-title\">All repositories</h2><p class=\"panel-desc\">Combined totals across every scanned repo; open a repository group in the sidebar for its full report.</p>",
    );
    let rows: Vec<Vec<String>> = multi
        .repos
        .iter()
        .map(|r| {
            let (_, code, _, _, bytes) = totals(&r.report.files);
            vec![
                format!("<span class=\"mono\">{}</span>", esc(&r.label)),
                esc(&r.source),
                num(r.report.files.len() as u64),
                num(code as u64),
                human_bytes(bytes),
            ]
        })
        .collect();
    s.push_str(&card(
        "Repositories",
        "One row per scanned repo or folder.",
        table(&["Repository", "Source", "Files", "Code", "Size"], &rows),
    ));
    if !multi.failures.is_empty() {
        let rows: Vec<Vec<String>> = multi
            .failures
            .iter()
            .map(|f| vec![esc(&f.label), esc(&f.source), esc(&f.error)])
            .collect();
        s.push_str(&card(
            "Failed sources",
            "These inputs could not be scanned (e.g. clone failure); the rest of the run completed normally.",
            table(&["Repository", "Source", "Error"], &rows),
        ));
    }
    s.push_str(&super::sections::overview(&ctx));
    s.push_str(&card(
        "Combined size treemap",
        "Largest files across all repos, grouped by repository and coloured by language hue.",
        super::charts::treemap_svg(&merged.files),
    ));
    s
}

pub fn render(multi: &MultiReport, top_n: usize) -> String {
    // (id, label, icon, content, group heading shown before this tab)
    let mut tabs: Vec<(String, String, &str, String, Option<String>)> = Vec::new();
    tabs.push((
        "all-overview".to_string(),
        "Overview".to_string(),
        "M2 2h5v5H2zM9 2h5v5H9zM2 9h5v5H2zM9 9h5v5H9z",
        combined_overview(multi, top_n),
        Some("All repositories".to_string()),
    ));
    for (i, repo) in multi.repos.iter().enumerate() {
        for (j, (id, label, path, content)) in sections_for(&repo.report, top_n, None)
            .into_iter()
            .enumerate()
        {
            tabs.push((
                format!("r{i}-{id}"),
                label.to_string(),
                path,
                content,
                if j == 0 {
                    Some(format!("{} ({})", repo.label, repo.source))
                } else {
                    None
                },
            ));
        }
    }

    let mut h = String::with_capacity(64 * 1024);
    h.push_str("<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">");
    h.push_str("<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">");
    h.push_str("<title>Codebase stats — multiple repositories</title><style>");
    h.push_str(theme::CSS);
    h.push_str("</style></head><body><div class=\"dws-shell\">");
    h.push_str("<a class=\"skip-link\" href=\"#main\">Skip to report</a>");

    h.push_str("<header class=\"dws-topbar\">");
    h.push_str("<span class=\"dws-brand\"><span class=\"mark\" aria-hidden=\"true\">cs</span><span>codebase-stats</span>");
    h.push_str(&format!(
        "<span class=\"crumb\">/ {} repositories</span></span>",
        num(multi.repos.len() as u64)
    ));
    h.push_str("<span class=\"spacer\"></span>");
    h.push_str("<span class=\"seg\" role=\"group\" aria-label=\"Theme\">");
    for (value, label) in [("system", "System"), ("light", "Light"), ("dark", "Dark")] {
        let pressed = if value == "system" { "true" } else { "false" };
        h.push_str(&format!(
            "<button type=\"button\" data-theme-set=\"{value}\" aria-pressed=\"{pressed}\">{label}</button>"
        ));
    }
    h.push_str("</span></header>");

    h.push_str("<div class=\"dws-workspace\">");
    h.push_str("<nav class=\"dws-sidebar\" aria-label=\"Report sections\"><div class=\"dws-nav-label\" id=\"nav-sections\">Report</div><div role=\"tablist\" aria-labelledby=\"nav-sections\">");
    for (idx, (id, label, path, _, heading)) in tabs.iter().enumerate() {
        if let Some(heading) = heading {
            h.push_str(&format!(
                "<div class=\"dws-nav-label\">{}</div>",
                esc(heading)
            ));
        }
        let selected = idx == 0;
        h.push_str(&format!(
            "<button type=\"button\" role=\"tab\" id=\"tab-{id}\" aria-controls=\"panel-{id}\" aria-selected=\"{}\" tabindex=\"{}\" class=\"dws-nav-item\">{}<span class=\"dws-nav-text\">{}</span></button>",
            if selected { "true" } else { "false" },
            if selected { 0 } else { -1 },
            icon(path),
            esc(label)
        ));
    }
    h.push_str("</div></nav>");

    h.push_str("<main class=\"dws-main\" id=\"main\" tabindex=\"-1\">");
    h.push_str("<div style=\"margin-bottom:12px\"><label class=\"dws-meta\" for=\"table-filter\">Filter tables </label><input id=\"table-filter\" type=\"search\" placeholder=\"Type to filter rows in all tables; click a column header to sort\" style=\"width:min(460px,100%)\"></div>");
    for (idx, (id, _, _, content, _)) in tabs.iter().enumerate() {
        h.push_str(&format!(
            "<section role=\"tabpanel\" id=\"panel-{id}\" aria-labelledby=\"tab-{id}\"{}>",
            if idx == 0 { "" } else { " hidden" }
        ));
        h.push_str(content);
        h.push_str("</section>");
    }
    let merged = merged_report(multi);
    h.push_str(&format!(
        "<footer>codebase-stats {} · {} repositories, {} failed · generated {} · {} binary skipped, {} oversized skipped, {} invalid UTF-8 skipped · per-repo signals are computed within each repo; combined views merge totals only</footer>",
        env!("CARGO_PKG_VERSION"),
        num(multi.repos.len() as u64),
        num(multi.failures.len() as u64),
        fmt_time(std::time::SystemTime::now()),
        num(merged.skipped_binary as u64),
        num(merged.skipped_large as u64),
        num(merged.skipped_invalid_utf8 as u64)
    ));
    h.push_str("</main></div></div>");
    h.push_str("<script>");
    h.push_str(JS);
    h.push_str("</script></body></html>");
    h
}
