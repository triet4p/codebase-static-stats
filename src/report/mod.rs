//! Report renderers, one module per output format.

pub mod html;
pub mod json;
pub mod text;

use crate::collect::ScanReport;

pub fn render_html(report: &ScanReport, top_n: usize) -> String {
    html::render(report, top_n)
}

pub fn render_text(report: &ScanReport) -> String {
    text::render_text(report)
}

pub fn render_json(report: &ScanReport, top_n: usize) -> String {
    json::render_json(report, top_n)
}
