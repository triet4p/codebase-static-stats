//! History tab: daily git activity (extracted from `sections` to keep
//! that file focused on the remaining tab assembly).

use super::sections::{card, cards, table, Ctx};
use crate::format::{html_escape as esc, num};
use crate::report::html::charts;

pub fn history(ctx: &Ctx) -> String {
    let mut s = String::from("<h2 class=\"dws-section-title\">History</h2><p class=\"panel-desc\">Daily commit activity (UTC) from <span class=\"mono\">git log --numstat</span>. Additions/deletions are lines changed in commits — not semantic new code; new-file additions count lines added by the first commit touching each path within the parsed window.</p>");
    let Some(git) = &ctx.report.git else {
        s.push_str("<div class=\"dws-status\">Git history skipped (not a git repository, or --no-git was given).</div>");
        return s;
    };
    if git.daily.is_empty() {
        s.push_str(
            "<div class=\"dws-status\">No commits parsed in the selected history window.</div>",
        );
        return s;
    }
    let total_add: u64 = git.daily.iter().map(|d| d.additions).sum();
    let total_del: u64 = git.daily.iter().map(|d| d.deletions).sum();
    let total_new: u64 = git.daily.iter().map(|d| d.new_file_additions).sum();
    let net = total_add as i64 - total_del as i64;
    let net_str = if net >= 0 {
        format!("+{}", num(net as u64))
    } else {
        format!("−{}", num(net.unsigned_abs()))
    };
    s.push_str(&cards(&[
        (&num(git.commits as u64), "Commits"),
        (&num(git.contributors.len() as u64), "Contributors"),
        (&num(git.daily.len() as u64), "Active days"),
        (&num(total_add), "Lines added"),
        (&num(total_del), "Lines deleted"),
        (&net_str, "Net lines"),
        (&num(total_new), "New-file lines added"),
    ]));
    let chart_days = &git.daily[git.daily.len().saturating_sub(90)..];
    s.push_str(&card(
        "Daily additions vs deletions",
        "Last 90 active days; additions above the baseline, deletions below. Hover a bar for exact values.",
        charts::daily_flow(chart_days),
    ));
    let rows: Vec<Vec<String>> = git
        .daily
        .iter()
        .rev()
        .take(30)
        .map(|d| {
            let net = if d.net() >= 0 {
                format!("+{}", num(d.net() as u64))
            } else {
                format!("−{}", num(d.net().unsigned_abs()))
            };
            vec![
                esc(&d.date),
                num(d.commits as u64),
                format!("+{}", num(d.additions)),
                format!("−{}", num(d.deletions)),
                net,
                num(d.files as u64),
                num(d.authors as u64),
                format!("+{}", num(d.new_file_additions)),
            ]
        })
        .collect();
    s.push_str(&card(
        "Latest active days",
        "Most recent 30 days with commits, newest first.",
        table(
            &[
                "Date (UTC)",
                "Commits",
                "Added",
                "Deleted",
                "Net",
                "Files",
                "Authors",
                "New-file +",
            ],
            &rows,
        ),
    ));
    s
}
