//! CSV report: one row per scanned file, for spreadsheets/scripts.

use crate::collect::ScanReport;
use crate::format::fmt_time;

pub(crate) fn cell(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

pub fn render_csv(report: &ScanReport) -> String {
    let mut s = String::from(
        "path,language,extension,top_dir,bytes,lines,code,comment,blank,markers,is_test,is_generated,is_minified,has_bom,has_license,functions,long_lines,modified\n",
    );
    for f in &report.files {
        s.push_str(&format!(
            "{path},{lang},{ext},{top},{bytes},{lines},{code},{comment},{blank},{markers},{is_test},{gen},{min},{bom},{lic},{fns},{long},{modified}\n",
            path = cell(&f.rel_path),
            lang = cell(&f.lang),
            ext = cell(&f.ext),
            top = cell(&f.top_dir),
            bytes = f.bytes,
            lines = f.lines,
            code = f.code,
            comment = f.comment,
            blank = f.blank,
            markers = f.marker_total(),
            is_test = f.is_test,
            gen = f.is_generated,
            min = f.is_minified,
            bom = f.has_bom,
            lic = f.has_license,
            fns = f.fn_count(),
            long = f.long_lines,
            modified = cell(&f.modified.map(fmt_time).unwrap_or_default()),
        ));
    }
    s
}
