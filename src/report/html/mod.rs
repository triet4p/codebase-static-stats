//! Tabbed HTML report shell (Databricks-style): 48px top bar, 200px
//! sidebar navigation, one panel per tab. Theme buttons switch between
//! system / light / dark; charts live in `charts.rs`, tab bodies in
//! `sections.rs`, tokens in `theme.css`.

pub mod charts;
pub mod coupling;
pub mod dependencies;
pub mod functions;
pub mod history;
pub mod hygiene;
pub mod multi;
pub mod sections;
mod theme;

use crate::collect::ScanReport;
use crate::format::{fmt_time, html_escape as esc, num};

const JS: &str = r##"
(function () {
  var root = document.documentElement;
  function applyTheme(value) {
    if (value === "light" || value === "dark") { root.setAttribute("data-theme", value); }
    else { root.removeAttribute("data-theme"); }
    document.querySelectorAll("[data-theme-set]").forEach(function (b) {
      b.setAttribute("aria-pressed", b.getAttribute("data-theme-set") === value ? "true" : "false");
    });
    try { localStorage.setItem("codebase-stats-theme", value); } catch (e) {}
  }
  var saved = "system";
  try { saved = localStorage.getItem("codebase-stats-theme") || "system"; } catch (e) {}
  applyTheme(saved);
  document.querySelectorAll("[data-theme-set]").forEach(function (b) {
    b.addEventListener("click", function () { applyTheme(b.getAttribute("data-theme-set")); });
  });

  var tabs = Array.prototype.slice.call(document.querySelectorAll('[role="tab"]'));
  function activate(id, focus) {
    tabs.forEach(function (tab) {
      var on = tab.id === id;
      tab.setAttribute("aria-selected", on ? "true" : "false");
      tab.tabIndex = on ? 0 : -1;
      var panel = document.getElementById(tab.getAttribute("aria-controls"));
      if (panel) { panel.hidden = !on; }
    });
    if (focus) { var el = document.getElementById(id); if (el) { el.focus(); } }
    try { history.replaceState(null, "", "#" + id.replace("tab-", "")); } catch (e) {}
  }
  tabs.forEach(function (tab, i) {
    tab.addEventListener("click", function () { activate(tab.id, false); });
    tab.addEventListener("keydown", function (ev) {
      var j = null;
      if (ev.key === "ArrowRight") { j = (i + 1) % tabs.length; }
      if (ev.key === "ArrowLeft") { j = (i + tabs.length - 1) % tabs.length; }
      if (ev.key === "Home") { j = 0; }
      if (ev.key === "End") { j = tabs.length - 1; }
      if (j !== null) { ev.preventDefault(); activate(tabs[j].id, true); }
    });
  });
  var fromHash = (location.hash || "").replace("#", "");
  var initial = tabs.filter(function (t) { return t.id === "tab-" + fromHash; })[0];
  // Table filter: hide rows not matching the query (all panels).
  var filterInput = document.getElementById("table-filter");
  if (filterInput) {
    filterInput.addEventListener("input", function () {
      var q = filterInput.value.toLowerCase();
      document.querySelectorAll(".dws-table tbody tr").forEach(function (tr) {
        tr.style.display = !q || tr.textContent.toLowerCase().indexOf(q) !== -1 ? "" : "none";
      });
    });
  }
  // Sortable headers: click a th to sort its table body by that column.
  document.querySelectorAll(".dws-table th").forEach(function (th) {
    th.style.cursor = "pointer";
    th.title = "Click to sort";
    th.addEventListener("click", function () {
      var table = th.closest("table");
      var tbody = table.querySelector("tbody");
      var idx = Array.prototype.indexOf.call(th.parentNode.children, th);
      var dir = th.getAttribute("data-sort-dir") === "asc" ? "desc" : "asc";
      th.setAttribute("data-sort-dir", dir);
      var rows = Array.prototype.slice.call(tbody.rows);
      rows.sort(function (a, b) {
        var av = a.cells[idx] ? a.cells[idx].textContent.trim() : "";
        var bv = b.cells[idx] ? b.cells[idx].textContent.trim() : "";
        var an = parseFloat(av.replace(/,/g, ""));
        var bn = parseFloat(bv.replace(/,/g, ""));
        var cmp = !isNaN(an) && !isNaN(bn) ? an - bn : (av < bv ? -1 : av > bv ? 1 : 0);
        return dir === "asc" ? cmp : -cmp;
      });
      rows.forEach(function (r) { tbody.appendChild(r); });
    });
  });
  if (initial) { activate(initial.id, false); }
})();
"##;

fn icon(path: &str) -> String {
    format!("<svg width=\"16\" height=\"16\" viewBox=\"0 0 16 16\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.5\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><path d=\"{path}\"/></svg>")
}

/// (id, label, icon path, content) for the 8 standard report tabs.
/// Shared by the single-repo shell and the multi-repo shell, which
/// prefixes ids per repository.
pub(crate) fn sections_for(
    report: &ScanReport,
    top_n: usize,
    diff: Option<&crate::analysis::diff::DiffReport>,
) -> Vec<(&'static str, &'static str, &'static str, String)> {
    let ctx = sections::Ctx::new(report, top_n, diff);
    vec![
        ("overview", "Overview", "M2 2h5v5H2zM9 2h5v5H9zM2 9h5v5H2zM9 9h5v5H9z", sections::overview(&ctx)),
        ("languages", "Languages", "M6 5L2.5 8 6 11M10 5l3.5 3L10 11", sections::languages(&ctx)),
        ("structure", "Structure", "M2 4.5A1.5 1.5 0 0 1 3.5 3H7l1.5 2H12.5A1.5 1.5 0 0 1 14 6.5V12a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 2 12z", sections::structure(&ctx)),
        ("history", "History", "M3 13V3M3 13h10M6 10V6.5M9 10V4M12 10V8", history::history(&ctx)),
        ("functions", "Functions & tests", "M3 13c2.5-6.5 4.5-9 10-9M4.5 8H9M5.8 11h3.4", functions::functions_tests(&ctx)),
        ("hygiene", "Hygiene", "M8 1.8 13 4v4c0 3-2.2 5.2-5 6.2C5.2 13.2 3 11 3 8V4zM5.8 8l1.7 1.7L10.6 6.6", sections::hygiene(&ctx)),
        ("dependencies", "Dependencies", "M8 1.8 14 5v6l-6 3.2L2 11V5zM2 5l6 3.2L14 5M8 8.2v6", dependencies::dependencies(&ctx)),
        ("files", "Files", "M4 1.8h5L12.5 5v9H4zM9 1.8V5h3.5", sections::files_tab(&ctx)),
    ]
}

pub fn render(
    report: &ScanReport,
    top_n: usize,
    diff: Option<&crate::analysis::diff::DiffReport>,
) -> String {
    let tabs = sections_for(report, top_n, diff);

    let mut h = String::with_capacity(48 * 1024);
    h.push_str("<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">");
    h.push_str("<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">");
    h.push_str("<title>Codebase stats</title><style>");
    h.push_str(theme::CSS);
    h.push_str("</style></head><body><div class=\"dws-shell\">");
    h.push_str("<a class=\"skip-link\" href=\"#main\">Skip to report</a>");

    // Top bar: brand + scanned root, theme segmented control.
    h.push_str("<header class=\"dws-topbar\">");
    h.push_str("<span class=\"dws-brand\"><span class=\"mark\" aria-hidden=\"true\">cs</span><span>codebase-stats</span>");
    h.push_str(&format!(
        "<span class=\"crumb\" title=\"{}\">/ {}</span></span>",
        esc(&report.root.display().to_string()),
        esc(&report.root.display().to_string())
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
    // Sidebar tab navigation.
    h.push_str("<nav class=\"dws-sidebar\" aria-label=\"Report sections\"><div class=\"dws-nav-label\" id=\"nav-sections\">Report</div><div role=\"tablist\" aria-labelledby=\"nav-sections\">");
    for (idx, (id, label, path, _)) in tabs.iter().enumerate() {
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

    // Main panels.
    h.push_str("<main class=\"dws-main\" id=\"main\" tabindex=\"-1\">");
    h.push_str("<div style=\"margin-bottom:12px\"><label class=\"dws-meta\" for=\"table-filter\">Filter tables </label><input id=\"table-filter\" type=\"search\" placeholder=\"Type to filter rows in all tables; click a column header to sort\" style=\"width:min(460px,100%)\"></div>");
    for (idx, (id, label, _, content)) in tabs.iter().enumerate() {
        h.push_str(&format!(
            "<section role=\"tabpanel\" id=\"panel-{id}\" aria-labelledby=\"tab-{id}\"{}>",
            if idx == 0 { "" } else { " hidden" }
        ));
        h.push_str(content);
        let _ = label;
        h.push_str("</section>");
    }
    h.push_str(&format!(
        "<footer>codebase-stats {} · generated {} · {} binary skipped, {} oversized skipped, {} invalid UTF-8 skipped · counts are static heuristics (comment syntax per language, function spans, test-file conventions) · <code>.gitignore</code> respected unless <code>--no-gitignore</code></footer>",
        env!("CARGO_PKG_VERSION"),
        fmt_time(std::time::SystemTime::now()),
        num(report.skipped_binary as u64),
        num(report.skipped_large as u64),
        num(report.skipped_invalid_utf8 as u64)
    ));
    h.push_str("</main></div></div>");
    h.push_str("<script>");
    h.push_str(JS);
    h.push_str("</script></body></html>");
    h
}
