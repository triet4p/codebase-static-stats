//! Report renderers, one module per output format.

pub mod csv;
pub mod html;
pub mod json;
pub mod md;
pub mod sarif;
pub mod text;

use crate::collect::ScanReport;

pub fn render_html(
    report: &ScanReport,
    top_n: usize,
    diff: Option<&crate::analysis::diff::DiffReport>,
) -> String {
    html::render(report, top_n, diff)
}

pub fn render_text(
    report: &ScanReport,
    diff: Option<&crate::analysis::diff::DiffReport>,
) -> String {
    text::render_text(report, diff)
}

pub fn render_json(
    report: &ScanReport,
    top_n: usize,
    diff: Option<&crate::analysis::diff::DiffReport>,
) -> String {
    json::render_json(report, top_n, diff)
}

pub fn render_md(
    report: &ScanReport,
    top_n: usize,
    diff: Option<&crate::analysis::diff::DiffReport>,
) -> String {
    md::render_md(report, top_n, diff)
}

pub fn render_csv(report: &ScanReport) -> String {
    csv::render_csv(report)
}

pub fn render_sarif(report: &ScanReport, top_n: usize) -> String {
    sarif::render_sarif(report, top_n)
}
