use codebase_stats::analysis::git::parse_git_log;

const BASE: u64 = 1_700_000_000;
const DAY: u64 = 86_400;

fn record(author: &str, ts: u64, numstat: &str) -> String {
    format!("\u{1e}abc123\u{1f}{author}\u{1f}{ts}\n{numstat}")
}

#[test]
fn parses_commits_churn_and_contributors() {
    let log = format!(
        "{}{}{}",
        record("Alice", BASE, "10\t2\tsrc/main.rs\n5\t0\tsrc/lib.rs\n"),
        record("Bob", BASE + 40 * DAY, "3\t1\tsrc/main.rs\n-\t-\timg.png\n"),
        record(
            "Alice",
            BASE + 100 * DAY,
            "1\t1\tsrc/{old.rs => new.rs}\n0\t4\tsrc/main.rs\n"
        ),
    );
    let r = parse_git_log(&log);
    assert_eq!(r.commits, 3);
    assert_eq!(
        r.contributors,
        [("Alice".to_string(), 2), ("Bob".to_string(), 1)]
    );
    // Windows measured back from the newest commit (BASE + 100d).
    assert_eq!((r.recent_30d, r.recent_90d), (1, 2));

    let main = &r.files["src/main.rs"];
    assert_eq!((main.commits, main.additions, main.deletions), (3, 13, 7));
    assert_eq!(main.churn(), 20);
    assert_eq!(main.last_ts, BASE + 100 * DAY);
    assert!(r.files.contains_key("src/new.rs"));
    assert_eq!(r.files["img.png"].churn(), 0);
}

#[test]
fn normalizes_rename_with_suffix_path() {
    let log = record("A", BASE, "2\t0\tsrc/{a => b}/x.rs\n");
    let r = parse_git_log(&log);
    assert!(r.files.contains_key("src/b/x.rs"));
}

#[test]
fn empty_log_is_empty_report() {
    let r = parse_git_log("");
    assert_eq!(r.commits, 0);
    assert!(r.files.is_empty() && r.contributors.is_empty());
}

#[test]
fn aggregates_daily_activity_in_utc() {
    // git log order is newest first. BASE is 2023-11-14 22:13 UTC, so
    // BASE + 1h stays on the 14th and BASE + 2d + 1h lands on the 16th.
    let log = format!(
        "{}{}{}",
        record(
            "Bob",
            BASE + 2 * DAY + 3600,
            "1\t1\tsrc/main.rs\n7\t0\tsrc/new.rs\n"
        ),
        record("Alice", BASE + 3600, "3\t1\tsrc/main.rs\n"),
        record("Alice", BASE, "10\t2\tsrc/main.rs\n5\t0\tsrc/lib.rs\n"),
    );
    let r = parse_git_log(&log);
    assert_eq!(r.daily.len(), 2);
    let d1 = &r.daily[0];
    assert_eq!(d1.date, "2023-11-14");
    assert_eq!((d1.commits, d1.additions, d1.deletions), (2, 18, 3));
    assert_eq!((d1.net(), d1.churn()), (15, 21));
    assert_eq!((d1.files, d1.authors), (2, 1));
    // Oldest-first: main.rs (10) and lib.rs (5) first touched that day.
    assert_eq!(d1.new_file_additions, 15);
    let d2 = &r.daily[1];
    assert_eq!(d2.date, "2023-11-16");
    assert_eq!((d2.commits, d2.additions, d2.deletions), (1, 8, 1));
    assert_eq!((d2.files, d2.authors), (2, 1));
    // new.rs first touched on the 16th; main.rs was already seen.
    assert_eq!(d2.new_file_additions, 7);
}
