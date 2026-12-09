//! Self-contained HTML report: inline CSS only, no scripts, no external assets.

use crate::format::{fmt_time, html_escape as esc, human_bytes, num, pct};
use crate::lang::color_for;
use crate::scan::{
    by_extension, by_language, by_top_dir, duplicates, line_buckets, size_buckets, totals,
    FileStat, ScanReport, MARKERS,
};

const CSS: &str = r#"
:root{--fg:#1c2333;--muted:#667085;--border:#d9dee8;--surface:#fff;--accent:#2563eb;--success:#178a50;--warning:#b54708;--error:#d92d20;--bg:#f4f6fa}
@media (prefers-color-scheme:dark){:root{--fg:#e6eaf2;--muted:#98a2b3;--border:#2b3446;--surface:#141a26;--accent:#6ea8ff;--success:#4cc38a;--warning:#f5a524;--error:#ff6b5e;--bg:#0d1117}}
*{box-sizing:border-box}body{margin:0;font:14px/1.5 system-ui,-apple-system,"Segoe UI",sans-serif;color:var(--fg);background:var(--bg)}
main{max-width:1080px;margin:0 auto;padding:24px 20px 48px}
h1{font-size:24px;margin:0 0 4px}h2{font-size:17px;margin:32px 0 10px}
.sub{color:var(--muted);font-size:13px;word-break:break-all}
.cards{display:grid;grid-template-columns:repeat(auto-fit,minmax(150px,1fr));gap:10px;margin:18px 0 4px}
.card{background:var(--surface);border:1px solid var(--border);border-radius:10px;padding:12px 14px}
.card b{display:block;font-size:22px}.card span{color:var(--muted);font-size:12px;text-transform:uppercase;letter-spacing:.04em}
section{background:var(--surface);border:1px solid var(--border);border-radius:10px;padding:16px 18px;margin-top:16px}
section h2{margin-top:0}
table{border-collapse:collapse;width:100%}th,td{padding:6px 8px;text-align:right;border-bottom:1px solid var(--border);white-space:nowrap}
th:first-child,td:first-child{text-align:left;white-space:normal;word-break:break-all}
th{color:var(--muted);font-size:12px;text-transform:uppercase;letter-spacing:.03em}
tr:last-child td{border-bottom:none}
.dot{display:inline-block;width:10px;height:10px;border-radius:50%;margin-right:7px;vertical-align:-1px}
.bar{height:8px;border-radius:4px;background:var(--border);overflow:hidden;min-width:90px}
.bar i{display:block;height:100%}
.mono{font-family:ui-monospace,SFMono-Regular,Consolas,monospace;font-size:12.5px}
.warn{color:var(--warning);font-weight:600}.bad{color:var(--error);font-weight:600}
footer{color:var(--muted);font-size:12px;margin-top:24px}
.cols{display:grid;grid-template-columns:1fr 1fr;gap:16px}@media(max-width:760px){.cols{grid-template-columns:1fr}}
"#;

fn bar(pct_of_max: f64, color: &str) -> String {
    let w = pct_of_max.clamp(0.0, 100.0);
    format!(r#"<div class="bar"><i style="width:{w:.1}%;background:{color}"></i></div>"#)
}

fn table(headers: &[&str], rows: &[Vec<String>]) -> String {
    let mut s = String::from("<table><thead><tr>");
    for h in headers {
        s.push_str(&format!("<th>{}</th>", esc(h)));
    }
    s.push_str("</tr></thead><tbody>");
    for r in rows {
        s.push_str("<tr>");
        for c in r {
            s.push_str(&format!("<td>{c}</td>"));
        }
        s.push_str("</tr>");
    }
    s.push_str("</tbody></table>");
    s
}

pub fn render(report: &ScanReport, top_n: usize) -> String {
    let files = &report.files;
    let (lines, code, _, _, bytes) = totals(files);
    let langs = by_language(files);
    let dirs = by_top_dir(files);
    let exts = by_extension(files);
    let dups = duplicates(files);
    let total_markers: u32 = files.iter().map(|f| f.marker_total()).sum();
    let marker_totals: Vec<u32> = MARKERS
        .iter()
        .enumerate()
        .map(|(i, _)| files.iter().map(|f| f.markers[i]).sum())
        .collect();

    let mut h = String::with_capacity(32 * 1024);
    h.push_str("<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">");
    h.push_str("<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">");
    h.push_str("<title>Codebase stats</title><style>");
    h.push_str(CSS);
    h.push_str("</style></head><body><main>");
    h.push_str("<h1>Codebase stats</h1>");
    h.push_str(&format!(
        "<div class=\"sub\">{} &middot; generated {} &middot; {} binary skipped, {} oversized skipped{}</div>",
        esc(&report.root.display().to_string()),
        fmt_time(std::time::SystemTime::now()),
        num(report.skipped_binary as u64),
        num(report.skipped_large as u64),
        if report.errors.is_empty() { String::new() } else { format!(" &middot; {} errors", num(report.errors.len() as u64)) },
    ));

    // Summary cards
    let cards = [
        (num(files.len() as u64), "Files"),
        (num(code as u64), "Code lines"),
        (num(lines as u64), "Total lines"),
        (num(langs.len() as u64), "Languages"),
        (human_bytes(bytes), "Text size"),
        (num(total_markers as u64), "TODO/FIXME/…"),
    ];
    h.push_str("<div class=\"cards\">");
    for (v, label) in cards {
        h.push_str(&format!(
            "<div class=\"card\"><b>{v}</b><span>{label}</span></div>"
        ));
    }
    h.push_str("</div>");

    // Languages
    let max_code = langs.first().map(|l| l.code).unwrap_or(0).max(1) as f64;
    let rows: Vec<Vec<String>> = langs
        .iter()
        .map(|l| {
            vec![
                format!(
                    r#"<span class="dot" style="background:{}"></span>{}"#,
                    color_for(&l.name),
                    esc(&l.name)
                ),
                num(l.files as u64),
                num(l.code as u64),
                num(l.comment as u64),
                num(l.blank as u64),
                num(l.lines as u64),
                pct(l.code as u64, code.max(1) as u64),
                bar(l.code as f64 * 100.0 / max_code, color_for(&l.name)),
            ]
        })
        .collect();
    h.push_str("<section><h2>By language</h2>");
    h.push_str(&table(
        &[
            "Language", "Files", "Code", "Comment", "Blank", "Lines", "Share", "",
        ],
        &rows,
    ));
    h.push_str("</section>");

    // Directories + extensions
    let max_dir = dirs.first().map(|d| d.code).unwrap_or(0).max(1) as f64;
    let dir_rows: Vec<Vec<String>> = dirs
        .iter()
        .map(|d| {
            vec![
                esc(&d.name),
                num(d.files as u64),
                num(d.code as u64),
                human_bytes(d.bytes),
                bar(d.code as f64 * 100.0 / max_dir, "var(--accent)"),
            ]
        })
        .collect();
    let ext_rows: Vec<Vec<String>> = exts
        .iter()
        .take(15)
        .map(|(e, c, l)| vec![esc(e), num(*c as u64), num(*l as u64)])
        .collect();
    h.push_str("<div class=\"cols\"><section><h2>By directory</h2>");
    h.push_str(&table(
        &["Directory", "Files", "Code", "Size", ""],
        &dir_rows,
    ));
    h.push_str("</section><section><h2>Top extensions</h2>");
    h.push_str(&table(&["Extension", "Files", "Code"], &ext_rows));
    h.push_str("</section></div>");

    // Distribution buckets
    let buckets = |data: Vec<(&str, u32)>| {
        let mx = data.iter().map(|(_, c)| *c).max().unwrap_or(0).max(1) as f64;
        let rows: Vec<Vec<String>> = data
            .iter()
            .map(|(label, c)| {
                vec![
                    esc(label),
                    num(*c as u64),
                    bar(*c as f64 * 100.0 / mx, "var(--accent)"),
                ]
            })
            .collect();
        table(&["Bucket", "Files", ""], &rows)
    };
    h.push_str("<div class=\"cols\"><section><h2>File size distribution</h2>");
    h.push_str(&buckets(size_buckets(files)));
    h.push_str("</section><section><h2>Lines-per-file distribution</h2>");
    h.push_str(&buckets(line_buckets(files)));
    h.push_str("</section></div>");

    // Largest / longest files
    let mut by_bytes: Vec<&FileStat> = files.iter().collect();
    by_bytes.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    let rows: Vec<Vec<String>> = by_bytes
        .iter()
        .take(top_n)
        .map(|f| {
            vec![
                format!(r#"<span class="mono">{}</span>"#, esc(&f.rel_path)),
                esc(&f.lang),
                num(f.bytes),
                human_bytes(f.bytes),
                num(f.code as u64),
            ]
        })
        .collect();
    h.push_str("<section><h2>Largest files</h2>");
    h.push_str(&table(
        &["File", "Language", "Bytes", "Size", "Code lines"],
        &rows,
    ));
    h.push_str("</section>");

    let mut by_lines: Vec<&FileStat> = files.iter().collect();
    by_lines.sort_by(|a, b| b.code.cmp(&a.code));
    let rows: Vec<Vec<String>> = by_lines
        .iter()
        .take(top_n)
        .map(|f| {
            vec![
                format!(r#"<span class="mono">{}</span>"#, esc(&f.rel_path)),
                esc(&f.lang),
                num(f.lines as u64),
                num(f.code as u64),
                num(f.max_line_len as u64),
            ]
        })
        .collect();
    h.push_str("<section><h2>Longest files (by code lines)</h2>");
    h.push_str(&table(
        &["File", "Language", "Lines", "Code", "Max line len"],
        &rows,
    ));
    h.push_str("</section>");

    // Markers
    let marker_summary: Vec<String> = MARKERS
        .iter()
        .zip(&marker_totals)
        .map(|(m, c)| format!("{}: <b>{}</b>", m, num(*c as u64)))
        .collect();
    h.push_str(&format!(
        "<section><h2>Markers</h2><p>{}</p>",
        marker_summary.join(" &middot; ")
    ));
    let mut with_markers: Vec<&FileStat> = files.iter().filter(|f| f.marker_total() > 0).collect();
    with_markers.sort_by(|a, b| b.marker_total().cmp(&a.marker_total()));
    if with_markers.is_empty() {
        h.push_str("<p>No TODO/FIXME/HACK/XXX markers found.</p>");
    } else {
        let rows: Vec<Vec<String>> = with_markers
            .iter()
            .take(top_n)
            .map(|f| {
                vec![
                    format!(r#"<span class="mono">{}</span>"#, esc(&f.rel_path)),
                    num(f.markers[0] as u64),
                    num(f.markers[1] as u64),
                    num(f.markers[2] as u64),
                    num(f.markers[3] as u64),
                ]
            })
            .collect();
        h.push_str(&table(&["File", "TODO", "FIXME", "HACK", "XXX"], &rows));
    }
    h.push_str("</section>");

    // Health signals
    let empty: Vec<&FileStat> = files.iter().filter(|f| f.is_empty()).collect();
    let huge: Vec<&FileStat> = files.iter().filter(|f| f.code >= 1000).collect();
    let no_nl: Vec<&FileStat> = files.iter().filter(|f| f.no_trailing_newline).collect();
    let total_long: u32 = files.iter().map(|f| f.long_lines).sum();
    let list = |title: &str, items: &[&FileStat], note: &dyn Fn(&FileStat) -> String| -> String {
        let mut s = format!("<h3>{title} ({})</h3>", num(items.len() as u64));
        if items.is_empty() {
            s.push_str("<p>None.</p>");
        } else {
            let rows: Vec<Vec<String>> = items
                .iter()
                .take(10)
                .map(|f| {
                    vec![
                        format!(r#"<span class="mono">{}</span>"#, esc(&f.rel_path)),
                        note(f),
                    ]
                })
                .collect();
            s.push_str(&table(&["File", "Detail"], &rows));
        }
        s
    };
    h.push_str("<section><h2>Health signals</h2>");
    h.push_str(&format!("<p>Long lines (&gt;{} chars): <b class=\"{}\">{}</b> &middot; files without trailing newline: <b class=\"{}\">{}</b></p>",
        crate::scan::LONG_LINE_LIMIT, if total_long > 0 { "warn" } else { "" }, num(total_long as u64),
        if no_nl.is_empty() { "" } else { "warn" }, num(no_nl.len() as u64)));
    h.push_str(&list("Empty files", &empty, &|_| "0 bytes".into()));
    h.push_str(&list("Files with ≥ 1000 code lines", &huge, &|f| {
        format!("{} code lines", num(f.code as u64))
    }));
    h.push_str(&list("Missing trailing newline", &no_nl, &|f| esc(&f.lang)));
    h.push_str("</section>");

    // Duplicates
    h.push_str("<section><h2>Duplicate files</h2>");
    if dups.is_empty() {
        h.push_str("<p>No byte-identical files found.</p>");
    } else {
        let rows: Vec<Vec<String>> = dups
            .iter()
            .take(10)
            .map(|(size, group, wasted)| {
                let names = group
                    .iter()
                    .map(|p| format!(r#"<span class="mono">{}</span>"#, esc(p)))
                    .collect::<Vec<_>>()
                    .join("<br>");
                vec![
                    names,
                    human_bytes(*size),
                    group.len().to_string(),
                    human_bytes(*wasted),
                ]
            })
            .collect();
        h.push_str(&table(&["Copies", "Each", "Count", "Wasted"], &rows));
    }
    h.push_str("</section>");

    // Recent / oldest
    let mut by_time: Vec<&FileStat> = files.iter().filter(|f| f.modified.is_some()).collect();
    by_time.sort_by(|a, b| b.modified.cmp(&a.modified));
    let fmt_rows = |items: &[&FileStat]| -> Vec<Vec<String>> {
        items
            .iter()
            .map(|f| {
                vec![
                    format!(r#"<span class="mono">{}</span>"#, esc(&f.rel_path)),
                    f.modified.map(fmt_time).unwrap_or_default(),
                ]
            })
            .collect()
    };
    let newest = fmt_rows(&by_time.iter().take(10).copied().collect::<Vec<_>>());
    // oldest = last 10 of descending order, oldest first
    let tail: Vec<&FileStat> = by_time.iter().rev().take(10).copied().collect();
    let oldest = fmt_rows(&tail);
    h.push_str("<div class=\"cols\"><section><h2>Recently modified</h2>");
    h.push_str(&table(&["File", "Modified (UTC)"], &newest));
    h.push_str("</section><section><h2>Oldest files</h2>");
    h.push_str(&table(&["File", "Modified (UTC)"], &oldest));
    h.push_str("</section></div>");

    if !report.errors.is_empty() {
        h.push_str("<section><h2>Scan errors</h2><ul>");
        for e in &report.errors {
            h.push_str(&format!("<li class=\"mono\">{}</li>", esc(e)));
        }
        h.push_str("</ul></section>");
    }

    h.push_str("<footer>codebase-stats 0.1.0 &middot; lines classified by comment syntax per language (strings containing comment markers may miscount) &middot; binary and oversized files skipped &middot; <code>.gitignore</code> respected unless <code>--no-gitignore</code></footer>");
    h.push_str("</main></body></html>");
    h
}
