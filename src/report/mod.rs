//! Report renderers, one module per output format.

pub mod csv;
pub mod html;
pub mod json;
pub mod md;
pub mod multi;
pub mod sarif;
pub mod text;

use crate::collect::MultiReport;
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

pub fn render_text_multi(multi: &MultiReport) -> String {
    multi::render_text_multi(multi)
}

pub fn render_json_multi(multi: &MultiReport, top_n: usize) -> String {
    multi::render_json_multi(multi, top_n)
}

pub fn render_md_multi(multi: &MultiReport, top_n: usize) -> String {
    multi::render_md_multi(multi, top_n)
}

pub fn render_csv_multi(multi: &MultiReport) -> String {
    multi::render_csv_multi(multi)
}

pub fn render_sarif_multi(multi: &MultiReport, top_n: usize) -> String {
    multi::render_sarif_multi(multi, top_n)
}

pub fn render_html_multi(multi: &MultiReport, top_n: usize) -> String {
    html::multi::render(multi, top_n)
}
