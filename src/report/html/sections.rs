//! Content of each report tab.

use crate::analysis::aggregate::{
    by_extension, by_language, by_top_dir, duplicates, eol_stats, function_stats, FunctionStats,
    LangAgg, TestRatio,
};
use crate::collect::{FileStat, ScanReport, MARKERS};
use crate::format::{fmt_time, html_escape as esc, human_bytes, num, pct};
use crate::report::html::charts;
use std::collections::HashMap;

pub struct Ctx<'a> {
    pub report: &'a ScanReport,
    pub top_n: usize,
    pub langs: Vec<LangAgg>,
    pub hues: HashMap<String, u16>,
    pub diff: Option<&'a crate::analysis::diff::DiffReport>,
}

impl<'a> Ctx<'a> {
    pub fn new(
        report: &'a ScanReport,
        top_n: usize,
        diff: Option<&'a crate::analysis::diff::DiffReport>,
    ) -> Self {
        let langs = by_language(&report.files);
        let names: Vec<String> = langs.iter().map(|l| l.name.clone()).collect();
        let hues = charts::series_hues(&names);
        Self {
            report,
            top_n,
            langs,
            hues,
            diff,
        }
    }
    pub fn files(&self) -> &[FileStat] {
        &self.report.files
    }
    pub fn hue(&self, name: &str) -> u16 {
        self.hues
            .get(name)
            .copied()
            .unwrap_or_else(|| crate::languages::hue_for(name))
    }
    pub fn ratio(&self) -> TestRatio {
        crate::analysis::aggregate::test_ratio(self.files())
    }
    pub fn fns(&self) -> FunctionStats {
        function_stats(self.files())
    }
    pub fn eol(&self) -> crate::analysis::aggregate::EolStats {
        eol_stats(self.files())
    }
}

pub(super) fn table(headers: &[&str], rows: &[Vec<String>]) -> String {
    let mut s = String::from("<div class=\"table-wrap\"><table class=\"dws-table\"><thead><tr>");
    for h in headers {
        s.push_str(&format!("<th>{}</th>", esc(h)));
    }
    s.push_str("</tr></thead><tbody>");
    if rows.is_empty() {
        s.push_str(&format!(
            "<tr><td colspan=\"{}\"><span class=\"dws-muted\">No rows.</span></td></tr>",
            headers.len()
        ));
    }
    for r in rows {
        s.push_str("<tr>");
        for c in r {
            s.push_str(&format!("<td>{c}</td>"));
        }
        s.push_str("</tr>");
    }
    s.push_str("</tbody></table></div>");
    s
}

pub(super) fn file_cell(path: &str) -> String {
    format!("<span class=\"mono\">{}</span>", esc(path))
}

fn dot(hue: u16) -> String {
    format!(
        "<span class=\"dot\" style=\"background:{}\"></span>",
        charts::hsl(hue)
    )
}

pub(super) fn cards(items: &[(&str, &str)]) -> String {
    let mut s = String::from("<div class=\"cards\">");
    for (v, label) in items {
        s.push_str(&format!(
            "<div class=\"dws-card stat\"><b title=\"{v}\">{v}</b><span>{label}</span></div>"
        ));
    }
    s.push_str("</div>");
    s
}

pub(super) fn card(title: &str, desc: &str, inner: String) -> String {
    format!("<section class=\"dws-card\"><h3 class=\"dws-subsection-title\">{title}</h3><p class=\"dws-meta\">{desc}</p>{inner}</section>")
}

fn lang_donut_parts(ctx: &Ctx, take: usize) -> Vec<(String, u64, u16)> {
    let mut parts: Vec<(String, u64, u16)> = ctx
        .langs
        .iter()
        .take(take)
        .map(|l| (l.name.clone(), l.code as u64, ctx.hue(&l.name)))
        .collect();
    let rest: u64 = ctx.langs.iter().skip(take).map(|l| l.code as u64).sum();
    if rest > 0 {
        parts.push((
            "Other".to_string(),
            rest,
            crate::languages::hue_for("Other"),
        ));
    }
    parts
}

pub fn overview(ctx: &Ctx) -> String {
    let files = ctx.files();
    let (lines, code, _, _, bytes) = crate::analysis::aggregate::totals(files);
    let ratio = ctx.ratio();
    let fns = ctx.fns();
    let markers: u32 = files.iter().map(|f| f.marker_total()).sum();
    let mut s = String::from("<h2 class=\"dws-section-title\">Overview</h2>");
    s.push_str(&format!(
        "<p class=\"panel-desc\">Static snapshot of <span class=\"mono\">{}</span> — {} lines scanned in total.</p>",
        esc(&ctx.report.root.display().to_string()),
        num(lines as u64)
    ));
    let n_files = num(files.len() as u64);
    let n_code = num(code as u64);
    let test_share = format!("{:.1}%", ratio.test_share_pct());
    let n_fns = num(fns.total as u64);
    let n_deps = num(ctx.report.dependencies.len() as u64);
    let n_markers = num(markers as u64);
    let commits_str = ctx.report.git.as_ref().map(|g| num(g.commits as u64));
    let imports_str = {
        let n: usize = ctx.files().iter().map(|f| f.imports.len()).sum();
        if n > 0 {
            Some(num(n as u64))
        } else {
            None
        }
    };
    let mut card_items: Vec<(&str, &str)> = vec![
        (&n_files, "Files scanned"),
        (&n_code, "Code lines"),
        (&test_share, "Test share of code"),
        (&n_fns, "Functions detected"),
        (&n_deps, "Dependencies"),
        (&n_markers, "TODO/FIXME markers"),
    ];
    if let Some(c) = &commits_str {
        card_items.push((c.as_str(), "Git commits"));
    }
    if let Some(s) = &imports_str {
        card_items.push((s.as_str(), "Import statements"));
    }
    s.push_str(&cards(&card_items));
    let parts = lang_donut_parts(ctx, 8);
    let legend_parts: Vec<(String, String, u16)> = parts
        .iter()
        .map(|(n, v, h)| {
            (
                n.clone(),
                format!("{} ({})", num(*v), pct(*v, code.max(1) as u64)),
                *h,
            )
        })
        .collect();
    let donut = charts::donut(&parts, &num(code as u64), "code lines");
    let dirs = by_top_dir(files);
    let max_dir = dirs.first().map(|d| d.code).unwrap_or(0).max(1) as f64;
    let mut bars = String::new();
    for d in dirs.iter().take(8) {
        bars.push_str(&charts::bar_row(
            &d.name,
            &num(d.code as u64),
            d.code as f64 / max_dir,
            crate::languages::hue_for(&d.name),
        ));
    }
    s.push_str("<div class=\"grid-2\">");
    s.push_str(&card(
        "Code lines by language",
        "Share of code lines; slice colours follow each language across the report.",
        format!(
            "<div class=\"chart-flex\">{donut}{}</div>",
            charts::legend(&legend_parts)
        ),
    ));
    s.push_str(&card(
        "Largest directories",
        "Code lines by top-level directory.",
        bars,
    ));
    s.push_str("</div>");
    let mut by_time: Vec<&FileStat> = files.iter().filter(|f| f.modified.is_some()).collect();
    by_time.sort_by_key(|f| std::cmp::Reverse(f.modified));
    let rows: Vec<Vec<String>> = by_time
        .iter()
        .take(5)
        .map(|f| {
            vec![
                file_cell(&f.rel_path),
                f.modified.map(fmt_time).unwrap_or_default(),
            ]
        })
        .collect();
    s.push_str(&card(
        "Recently modified",
        "Newest files by modification time (UTC).",
        table(&["File", "Modified (UTC)"], &rows),
    ));
    if let Some(d) = ctx.diff {
        let signed = |v: i64| -> String {
            if v >= 0 {
                format!("+{}", num(v as u64))
            } else {
                format!("−{}", num(v.unsigned_abs()))
            }
        };
        let row = |label: &str, m: crate::analysis::diff::MetricDelta| -> Vec<String> {
            vec![
                label.to_string(),
                num(m.baseline as u64),
                num(m.current as u64),
                signed(m.delta()),
            ]
        };
        let rows = vec![
            row("Files", d.files),
            row("Code lines", d.code),
            row("Total lines", d.lines),
            row("Markers (total)", d.markers_total),
            row("Clone pairs", d.clones),
            row("File cycles", d.file_cycles),
            row("Package cycles", d.package_cycles),
            row("Max file code lines", d.max_file_code),
            row("Max function length", d.max_function_len),
        ];
        s.push_str(&card(
            "Diff vs baseline",
            &format!(
                "Baseline: <span class=\"mono\">{}</span> — delta = current − baseline.",
                esc(&d.baseline_root)
            ),
            table(&["Metric", "Baseline", "Current", "Delta"], &rows),
        ));
    }
    let _ = bytes;
    s
}

pub fn languages(ctx: &Ctx) -> String {
    let (_, code, _, _, _) = crate::analysis::aggregate::totals(ctx.files());
    let max_code = ctx.langs.first().map(|l| l.code).unwrap_or(0).max(1) as f64;
    let rows: Vec<Vec<String>> = ctx
        .langs
        .iter()
        .map(|l| {
            vec![
                format!("{}{}", dot(ctx.hue(&l.name)), esc(&l.name)),
                num(l.files as u64),
                num(l.code as u64),
                num(l.test_code as u64),
                num(l.comment as u64),
                num(l.blank as u64),
                num(l.lines as u64),
                pct(l.code as u64, code.max(1) as u64),
                charts::bar_row("", "", l.code as f64 / max_code, ctx.hue(&l.name)),
            ]
        })
        .collect();
    let mut s = String::from("<h2 class=\"dws-section-title\">Languages</h2><p class=\"panel-desc\">Lines classified by each language comment syntax. Test columns count files matched by test naming/directory conventions.</p>");
    s.push_str(&card(
        "By language",
        "Sorted by code lines, descending.",
        table(
            &[
                "Language",
                "Files",
                "Code",
                "Test code",
                "Comment",
                "Blank",
                "Lines",
                "Share",
                "",
            ],
            &rows,
        ),
    ));
    if let Some(d) = ctx.diff {
        let rows: Vec<Vec<String>> = d
            .languages
            .iter()
            .map(|l| {
                let delta = l.delta_code();
                let text = if delta >= 0 {
                    format!("+{}", num(delta as u64))
                } else {
                    format!("−{}", num(delta.unsigned_abs()))
                };
                vec![
                    esc(&l.name),
                    num(l.baseline_code as u64),
                    num(l.current_code as u64),
                    text,
                ]
            })
            .collect();
        s.push_str(&card(
            "Code change by language vs baseline",
            "Baseline code lines from the --diff JSON report; delta = current − baseline.",
            table(
                &["Language", "Baseline code", "Current code", "Delta"],
                &rows,
            ),
        ));
    }
    s
}

pub fn structure(ctx: &Ctx) -> String {
    let files = ctx.files();
    let dirs = by_top_dir(files);
    let max_dir = dirs.first().map(|d| d.code).unwrap_or(0).max(1) as f64;
    let dir_rows: Vec<Vec<String>> = dirs
        .iter()
        .map(|d| {
            vec![
                esc(&d.name),
                num(d.files as u64),
                num(d.code as u64),
                human_bytes(d.bytes),
                charts::bar_row(
                    "",
                    "",
                    d.code as f64 / max_dir,
                    crate::languages::hue_for("dir"),
                ),
            ]
        })
        .collect();
    let ext_rows: Vec<Vec<String>> = by_extension(files)
        .iter()
        .take(15)
        .map(|(e, c, l)| vec![esc(e), num(*c as u64), num(*l as u64)])
        .collect();
    let bucket_card = |title: &str, data: Vec<(&str, u32)>| {
        let mx = data.iter().map(|(_, c)| *c).max().unwrap_or(0).max(1) as f64;
        let inner: String = data
            .iter()
            .enumerate()
            .map(|(i, (label, c))| {
                charts::bar_row(
                    label,
                    &num(*c as u64),
                    *c as f64 / mx,
                    (210 + i as u16 * 47) % 360,
                )
            })
            .collect::<Vec<_>>()
            .join("");
        card(title, "Number of files per bucket.", inner)
    };
    let mut s = String::from("<h2 class=\"dws-section-title\">Structure</h2><p class=\"panel-desc\">Where the code lives and how files are sized.</p><div class=\"grid-2\">");
    s.push_str(&card(
        "By directory",
        "Top-level directory of each file; (root) means the scanned root itself.",
        table(&["Directory", "Files", "Code", "Size", ""], &dir_rows),
    ));
    s.push_str(&card(
        "Top extensions",
        "Most code-carrying extensions.",
        table(&["Extension", "Files", "Code lines"], &ext_rows),
    ));
    s.push_str(&bucket_card(
        "File size distribution",
        crate::analysis::aggregate::size_buckets(files),
    ));
    s.push_str(&bucket_card(
        "Lines-per-file distribution",
        crate::analysis::aggregate::line_buckets(files),
    ));
    s.push_str("</div>");
    s.push_str(&crate::report::html::coupling::import_coupling_card(ctx));
    s
}

pub fn functions_tests(ctx: &Ctx) -> String {
    let ratio = ctx.ratio();
    let fns = ctx.fns();
    let mut s = String::from("<h2 class=\"dws-section-title\">Functions &amp; tests</h2><p class=\"panel-desc\">Test files are matched by directory (`tests/`, `__tests__/`, ...) and naming (`test_*`, `*_test.*`, `*.test.*`, `*.spec.*`) conventions. Function spans run from one detected function start to just before the next — an approximation, see README.</p>");
    s.push_str(&cards(&[
        (
            &format!("{:.1}%", ratio.test_share_pct()),
            "Test share of code",
        ),
        (&num(ratio.test_code as u64), "Test code lines"),
        (&num(ratio.prod_code as u64), "Production code lines"),
        (&num(fns.total as u64), "Functions detected"),
        (&format!("{:.1}", fns.avg_len), "Avg function lines"),
        (&num(fns.median_len as u64), "Median function lines"),
    ]));
    let rows: Vec<Vec<String>> = ctx
        .langs
        .iter()
        .filter(|l| l.test_files > 0 || l.test_code > 0)
        .map(|l| {
            let prod = l.code - l.test_code;
            vec![
                format!("{}{}", dot(ctx.hue(&l.name)), esc(&l.name)),
                num(l.test_files as u64),
                num(l.test_code as u64),
                num(prod as u64),
                pct(l.test_code as u64, l.code.max(1) as u64),
            ]
        })
        .collect();
    let lens: Vec<u32> = ctx
        .files()
        .iter()
        .flat_map(|f| f.functions.iter().map(|x| x.len_lines))
        .collect();
    let buckets: [(&str, u32); 5] = [
        (
            "1–10 lines",
            lens.iter().filter(|&&x| x <= 10).count() as u32,
        ),
        (
            "11–25 lines",
            lens.iter().filter(|&&x| (11..=25).contains(&x)).count() as u32,
        ),
        (
            "26–50 lines",
            lens.iter().filter(|&&x| (26..=50).contains(&x)).count() as u32,
        ),
        (
            "51–100 lines",
            lens.iter().filter(|&&x| (51..=100).contains(&x)).count() as u32,
        ),
        (
            "> 100 lines",
            lens.iter().filter(|&&x| x > 100).count() as u32,
        ),
    ];
    let mx = buckets.iter().map(|(_, c)| *c).max().unwrap_or(0).max(1) as f64;
    let hist: String = buckets
        .iter()
        .enumerate()
        .map(|(i, (label, c))| {
            charts::bar_row(
                label,
                &num(*c as u64),
                *c as f64 / mx,
                (160 + i as u16 * 53) % 360,
            )
        })
        .collect::<Vec<_>>()
        .join("");
    let long_rows: Vec<Vec<String>> =
        crate::analysis::aggregate::longest_functions(ctx.files(), ctx.top_n)
            .iter()
            .map(|(file, name, line, len)| {
                vec![
                    format!("<span class=\"mono\">{}:{}</span>", esc(file), line),
                    esc(name),
                    format!("{} lines", num(*len as u64)),
                ]
            })
            .collect();
    s.push_str("<div class=\"grid-2\">");
    s.push_str(&card(
        "Test vs production by language",
        "Only languages with test files are listed.",
        table(
            &[
                "Language",
                "Test files",
                "Test code",
                "Prod code",
                "Test share",
            ],
            &rows,
        ),
    ));
    s.push_str(&card(
        "Function length distribution",
        "Detected function spans bucketed by length.",
        hist,
    ));
    s.push_str("</div>");
    s.push_str(&card(
        "Longest functions",
        "Heuristic detection (keyword-led declarations, arrow assignments, C-style declarations).",
        table(&["Location", "Function", "Span"], &long_rows),
    ));
    s
}

pub fn hygiene(ctx: &Ctx) -> String {
    let files = ctx.files();
    let eol = ctx.eol();
    let total_long: u32 = files.iter().map(|f| f.long_lines).sum();
    let mut s = String::from("<h2 class=\"dws-section-title\">Hygiene</h2><p class=\"panel-desc\">Markers, line-ending/indent consistency and other cheap static signals.</p>");
    s.push_str(&cards(&[
        (&num(eol.mixed_files as u64), "Mixed-EOL files"),
        (&num(eol.crlf_files as u64), "CRLF files"),
        (&num(eol.lf_files as u64), "LF files"),
        (&num(eol.tab_files as u64), "Tab-indented files"),
        (&num(total_long as u64), "Lines over 120 chars"),
        (
            &num(ctx.report.skipped_invalid_utf8 as u64),
            "Invalid UTF-8 skipped",
        ),
    ]));

    let marker_totals: Vec<String> = MARKERS
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let c: u32 = files.iter().map(|f| f.markers[i]).sum();
            format!(
                "<span class=\"dws-pill\">{m} <b>{}</b></span>",
                num(c as u64)
            )
        })
        .collect();
    let mut with_markers: Vec<&FileStat> = files.iter().filter(|f| f.marker_total() > 0).collect();
    with_markers.sort_by_key(|f| std::cmp::Reverse(f.marker_total()));
    let marker_table = if with_markers.is_empty() {
        "<div class=\"dws-status dws-status--success\">No TODO/FIXME/HACK/XXX markers found.</div>"
            .to_string()
    } else {
        let rows: Vec<Vec<String>> = with_markers
            .iter()
            .take(ctx.top_n)
            .map(|f| {
                vec![
                    file_cell(&f.rel_path),
                    num(f.markers[0] as u64),
                    num(f.markers[1] as u64),
                    num(f.markers[2] as u64),
                    num(f.markers[3] as u64),
                ]
            })
            .collect();
        table(&["File", "TODO", "FIXME", "HACK", "XXX"], &rows)
    };
    s.push_str(&card(
        "Markers",
        &format!(
            "Top files by marker count. Totals: {}",
            marker_totals.join(" ")
        ),
        marker_table,
    ));

    let list = |title: &str, items: &[&FileStat], note: &dyn Fn(&FileStat) -> String| {
        let mut inner = format!(
            "<h4 class=\"dws-subsection-title\">{title} ({})</h4>",
            num(items.len() as u64)
        );
        if items.is_empty() {
            inner.push_str("<p class=\"dws-meta\">None.</p>");
        } else {
            let rows: Vec<Vec<String>> = items
                .iter()
                .take(10)
                .map(|f| vec![file_cell(&f.rel_path), note(f)])
                .collect();
            inner.push_str(&table(&["File", "Detail"], &rows));
        }
        inner
    };
    let empty: Vec<&FileStat> = files.iter().filter(|f| f.is_empty()).collect();
    let huge: Vec<&FileStat> = files.iter().filter(|f| f.code >= 1000).collect();
    let no_nl: Vec<&FileStat> = files.iter().filter(|f| f.no_trailing_newline).collect();
    let mut health = String::new();
    health.push_str(&list("Empty files", &empty, &|_| "0 bytes".into()));
    health.push_str(&list("At least 1000 code lines", &huge, &|f| {
        format!("{} code lines", num(f.code as u64))
    }));
    health.push_str(&list("Missing trailing newline", &no_nl, &|f| esc(&f.lang)));
    s.push_str(&card(
        "Health signals",
        "Files worth a second look.",
        health,
    ));

    let dup_inner = {
        let dups = duplicates(files);
        if dups.is_empty() {
            "<div class=\"dws-status dws-status--success\">No byte-identical files found.</div>"
                .to_string()
        } else {
            let rows: Vec<Vec<String>> = dups
                .iter()
                .take(10)
                .map(|(size, group, wasted)| {
                    let names = group
                        .iter()
                        .map(|p| file_cell(p))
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
            table(&["Copies", "Each", "Count", "Wasted"], &rows)
        }
    };
    {
        let (git_desc, git_inner) = match &ctx.report.git {
            Some(git) => {
                let desc = format!(
                    "{} commits · {} contributors · last 30d: {} · last 90d: {} · ranked by churn × size.",
                    num(git.commits as u64),
                    num(git.contributors.len() as u64),
                    num(git.recent_30d as u64),
                    num(git.recent_90d as u64)
                );
                let hotspots = crate::analysis::aggregate::git_hotspots(files, git, ctx.top_n);
                let inner = if hotspots.is_empty() {
                    "<p class=\"dws-meta\">No tracked-file history in range.</p>".to_string()
                } else {
                    let rows: Vec<Vec<String>> = hotspots
                        .iter()
                        .map(|h| {
                            vec![
                                file_cell(&h.path),
                                num(h.churn),
                                num(h.commits as u64),
                                num(h.code as u64),
                                fmt_time(
                                    std::time::UNIX_EPOCH
                                        + std::time::Duration::from_secs(h.last_ts),
                                ),
                            ]
                        })
                        .collect();
                    table(
                        &[
                            "File",
                            "Churn",
                            "Commits",
                            "Code lines",
                            "Last commit (UTC)",
                        ],
                        &rows,
                    )
                };
                (desc, inner)
            }
            None => (
                "Not a git repository (or --no-git was given).".to_string(),
                "<div class=\"dws-status\">Git history skipped.</div>".to_string(),
            ),
        };
        let pairs = crate::analysis::clones::clone_pairs(files, ctx.top_n);
        let clone_inner = if pairs.is_empty() {
            "<div class=\"dws-status dws-status--success\">No cloned blocks above threshold (5-line shingles, at least 2 shared, at least 10% containment).</div>".to_string()
        } else {
            let rows: Vec<Vec<String>> = pairs
                .iter()
                .map(|p| {
                    vec![
                        file_cell(&p.file_a),
                        file_cell(&p.file_b),
                        num(p.shared_shingles as u64),
                        format!("{:.1}%", p.containment_pct),
                        num(p.est_lines as u64),
                    ]
                })
                .collect();
            table(
                &[
                    "File A",
                    "File B",
                    "Shared blocks",
                    "Containment",
                    "Est. lines",
                ],
                &rows,
            )
        };
        s.push_str("<div class=\"grid-2\">");
        s.push_str(&card("Git hotspots", &git_desc, git_inner));
        s.push_str(&card(
            "Clone pairs",
            "File pairs sharing normalized 5-line blocks.",
            clone_inner,
        ));
        s.push_str("</div>");
    }
    s.push_str(&card(
        "Duplicate files",
        "Byte-identical non-empty files and the space they waste.",
        dup_inner,
    ));
    s
}

pub fn files_tab(ctx: &Ctx) -> String {
    let files = ctx.files();
    let mut by_bytes: Vec<&FileStat> = files.iter().collect();
    by_bytes.sort_by_key(|f| std::cmp::Reverse(f.bytes));
    let rows: Vec<Vec<String>> = by_bytes
        .iter()
        .take(ctx.top_n)
        .map(|f| {
            vec![
                file_cell(&f.rel_path),
                format!("{}{}", dot(ctx.hue(&f.lang)), esc(&f.lang)),
                human_bytes(f.bytes),
                num(f.code as u64),
            ]
        })
        .collect();
    let mut s = String::from("<h2 class=\"dws-section-title\">Files</h2><p class=\"panel-desc\">Largest and longest files, plus recent activity.</p>");
    s.push_str(&card(
        "Largest files",
        "By size in bytes.",
        table(&["File", "Language", "Size", "Code lines"], &rows),
    ));
    let mut by_code: Vec<&FileStat> = files.iter().collect();
    by_code.sort_by_key(|f| std::cmp::Reverse(f.code));
    let rows: Vec<Vec<String>> = by_code
        .iter()
        .take(ctx.top_n)
        .map(|f| {
            vec![
                file_cell(&f.rel_path),
                num(f.lines as u64),
                num(f.code as u64),
                num(f.max_line_len as u64),
            ]
        })
        .collect();
    s.push_str(&card(
        "Longest files",
        "By code lines.",
        table(&["File", "Lines", "Code", "Max line length"], &rows),
    ));
    let mut by_time: Vec<&FileStat> = files.iter().filter(|f| f.modified.is_some()).collect();
    by_time.sort_by_key(|f| std::cmp::Reverse(f.modified));
    let fmt_rows = |items: &[&FileStat]| -> Vec<Vec<String>> {
        items
            .iter()
            .map(|f| {
                vec![
                    file_cell(&f.rel_path),
                    f.modified.map(fmt_time).unwrap_or_default(),
                ]
            })
            .collect()
    };
    let newest: Vec<&FileStat> = by_time.iter().take(10).copied().collect();
    let oldest: Vec<&FileStat> = by_time.iter().rev().take(10).copied().collect();
    s.push_str("<div class=\"grid-2\">");
    s.push_str(&card(
        "Recently modified",
        "Newest first (UTC).",
        table(&["File", "Modified (UTC)"], &fmt_rows(&newest)),
    ));
    s.push_str(&card(
        "Oldest files",
        "Oldest first (UTC).",
        table(&["File", "Modified (UTC)"], &fmt_rows(&oldest)),
    ));
    s.push_str("</div>");
    if !ctx.report.errors.is_empty() {
        let items: String = ctx
            .report
            .errors
            .iter()
            .map(|e| format!("<li class=\"mono\">{}</li>", esc(e)))
            .collect();
        s.push_str(&format!(
            "<section class=\"dws-status dws-status--error\"><h3 class=\"dws-subsection-title\">Scan errors</h3><ul>{items}</ul></section>"
        ));
    }
    s
}
