//! Functions & tests tab: length/complexity distributions, doc and
//! public-API coverage, and static test gaps (extracted from
//! `sections` to keep that file focused).

use super::sections::{card, cards, dot, file_cell, table, Ctx};
use crate::format::{html_escape as esc, num, pct};
use crate::report::html::charts;

pub fn functions_tests(ctx: &Ctx) -> String {
    let ratio = ctx.ratio();
    let fns = ctx.fns();
    let doc_share_str = format!(
        "{:.1}%",
        if fns.total > 0 {
            fns.documented as f64 / fns.total as f64 * 100.0
        } else {
            0.0
        }
    );
    let max_cx_str = num(fns.max_complexity as u64);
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
        (&doc_share_str, "Functions documented"),
        (&max_cx_str, "Max complexity (est.)"),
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
    let cx_buckets = crate::analysis::aggregate::complexity_buckets(ctx.files());
    let cx_mx = cx_buckets.iter().map(|(_, c)| *c).max().unwrap_or(0).max(1) as f64;
    let cx_hist: String = cx_buckets
        .iter()
        .enumerate()
        .map(|(i, (label, c))| {
            charts::bar_row(
                label,
                &num(*c as u64),
                *c as f64 / cx_mx,
                (160 + i as u16 * 53) % 360,
            )
        })
        .collect();
    let complex_rows: Vec<Vec<String>> =
        crate::analysis::aggregate::most_complex_functions(ctx.files(), ctx.top_n)
            .iter()
            .map(|(file, name, line, len, cx)| {
                vec![
                    format!("<span class=\"mono\">{}:{}</span>", esc(file), line),
                    esc(name),
                    num(*cx as u64),
                    format!("{} lines", num(*len as u64)),
                ]
            })
            .collect();
    s.push_str(&card(
        "Most complex functions",
        "Approximate cyclomatic complexity: 1 + branch tokens (if/for/while/case/catch, &amp;&amp;, ||, match arms, ternary ?) on code lines of the span. Strings are not parsed out.",
        table(
            &["Location", "Function", "Complexity", "Span"],
            &complex_rows,
        ),
    ));
    s.push_str(&card(
        "Complexity distribution",
        "Detected functions bucketed by estimated complexity.",
        cx_hist,
    ));
    let public_rows: Vec<Vec<String>> =
        crate::analysis::aggregate::top_public_files(ctx.files(), ctx.top_n)
            .iter()
            .map(|(file, c)| vec![file_cell(file), num(*c as u64)])
            .collect();
    let doc_inner = format!(
        "<p class=\"dws-meta\">{} of {} detected functions ({}) carry a doc/comment line immediately above the declaration (attributes skipped) or a docstring right after it. Public/exported functions detected: {}.</p>",
        num(fns.documented as u64),
        num(fns.total as u64),
        doc_share_str,
        num(fns.public_total as u64)
    );
    s.push_str("<div class=\"grid-2\">");
    s.push_str(&card(
        "Public API surface",
        "Detected pub/exported declarations per file (Rust pub (crate excluded), JS/TS export, Python top-level non-underscore def, Go capitalized name, Java/C# public).",
        table(&["File", "Public functions"], &public_rows),
    ));
    s.push_str(&card(
        "Documentation coverage",
        "Heuristic: a comment directly above the declaration counts as documented.",
        doc_inner,
    ));
    s.push_str("</div>");
    let gaps = crate::languages::test_gaps(ctx.files());
    let gaps_inner = if gaps.prod_without_test.is_empty() && gaps.tests_without_assert.is_empty() {
        "<div class=\"dws-status dws-status--success\">No production files lack a paired test file, and every test file contains an assert/expect line (by naming/path convention).</div>".to_string()
    } else {
        let mut h = String::new();
        if !gaps.prod_without_test.is_empty() {
            let rows: Vec<Vec<String>> = gaps
                .prod_without_test
                .iter()
                .take(ctx.top_n)
                .map(|p| vec![file_cell(p)])
                .collect();
            h.push_str(&format!(
                "<p class=\"dws-meta\">{} production file(s) without a paired test file:</p>",
                num(gaps.prod_without_test.len() as u64)
            ));
            h.push_str(&table(&["Production file"], &rows));
        }
        if !gaps.tests_without_assert.is_empty() {
            let rows: Vec<Vec<String>> = gaps
                .tests_without_assert
                .iter()
                .take(ctx.top_n)
                .map(|p| vec![file_cell(p)])
                .collect();
            h.push_str(&format!(
                "<p class=\"dws-meta\">{} test file(s) without any assert/expect line:</p>",
                num(gaps.tests_without_assert.len() as u64)
            ));
            h.push_str(&table(&["Test file"], &rows));
        }
        h
    };
    s.push_str(&card(
        "Test gaps (static heuristic)",
        "Pairing by core module name and parent path (modulo a leading src/tests-style segment); entrypoints (main/index/mod/lib) are exempt. Assert detection looks for assert/expect( on code lines.",
        gaps_inner,
    ));
    s
}
