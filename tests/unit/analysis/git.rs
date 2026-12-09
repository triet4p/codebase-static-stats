use codebase_stats::analysis::git::{
    oldest_markers, ownership_by_dir, parse_blame, parse_git_log, BlameMark, GitFile, GitReport,
};
use codebase_stats::collect::FileStat;
use std::collections::HashMap;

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

#[test]
fn parses_blame_porcelain_markers() {
    let text = "\
aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa 1 1 2
author Alice
author-time 1700000000
\t// TODO first
bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb 1 2 1
author Bob
author-time 1700086400
\tlet x = 1; // FIXME second
cccccccccccccccccccccccccccccccccccccccc 2 3 1
author Alice
author-time 1700172800
\tlet y = 2;
";
    let marks = parse_blame(text, "src/a.rs");
    assert_eq!(marks.len(), 2);
    assert_eq!(
        (
            marks[0].line,
            marks[0].marker.as_str(),
            marks[0].author.as_str(),
            marks[0].timestamp
        ),
        (1, "TODO", "Alice", 1_700_000_000)
    );
    assert_eq!(
        (
            marks[1].line,
            marks[1].marker.as_str(),
            marks[1].author.as_str()
        ),
        (2, "FIXME", "Bob")
    );
}

fn gap_file_stat(rel: &str, top_dir: &str) -> FileStat {
    FileStat {
        rel_path: rel.to_string(),
        lang: "Rust".to_string(),
        ext: ".rs".to_string(),
        bytes: 0,
        lines: 0,
        code: 0,
        blank: 0,
        comment: 0,
        markers: [0; 4],
        long_lines: 0,
        max_line_len: 0,
        no_trailing_newline: false,
        modified: None,
        top_dir: top_dir.to_string(),
        hash: 0,
        is_test: false,
        functions: Vec::new(),
        crlf_lines: 0,
        lf_lines: 0,
        tab_lines: 0,
        space_lines: 0,
        clone_shingles: Vec::new(),
        clone_lines: 0,
        clone_shingles_type2: Vec::new(),
        asserts: 0,
        has_license: false,
        is_generated: false,
        is_minified: false,
        has_bom: false,
        imports: Vec::new(),
    }
}

fn git_file(commits: u32, last_ts: u64, authors: &[(&str, u32)]) -> GitFile {
    GitFile {
        commits,
        authors: authors.iter().map(|(a, c)| (a.to_string(), *c)).collect(),
        last_ts,
        ..Default::default()
    }
}

#[test]
fn ownership_and_oldest_markers() {
    let files = vec![
        gap_file_stat("src/a.rs", "src"),
        gap_file_stat("src/b.rs", "src"),
        gap_file_stat("tests/c.rs", "tests"),
    ];
    let git = GitReport {
        files: HashMap::from([
            (
                "src/a.rs".to_string(),
                git_file(3, BASE + 100 * DAY, &[("Alice", 2), ("Bob", 1)]),
            ),
            (
                "src/b.rs".to_string(),
                git_file(2, BASE + 90 * DAY, &[("Bob", 1), ("Carol", 1)]),
            ),
            (
                "tests/c.rs".to_string(),
                git_file(2, BASE + 10 * DAY, &[("Carol", 2)]),
            ),
        ]),
        blame: vec![
            BlameMark {
                path: "src/a.rs".to_string(),
                line: 3,
                marker: "TODO".to_string(),
                author: "Bob".to_string(),
                timestamp: BASE + 10 * DAY,
            },
            BlameMark {
                path: "src/b.rs".to_string(),
                line: 7,
                marker: "FIXME".to_string(),
                author: "Alice".to_string(),
                timestamp: BASE,
            },
        ],
        ..Default::default()
    };
    let own = ownership_by_dir(&files, &git);
    assert_eq!(own.len(), 2);
    let src = own.iter().find(|o| o.dir == "src").unwrap();
    assert_eq!((src.commits, src.authors, src.tracked_files), (5, 3, 2));
    assert_eq!(src.top_author, "Alice");
    assert!((src.top_share_pct - 40.0).abs() < 0.01);
    assert_eq!(src.bus_factor_50, 2);
    let tests = own.iter().find(|o| o.dir == "tests").unwrap();
    assert_eq!(tests.bus_factor_50, 1);

    let oldest = oldest_markers(&git, 10);
    assert_eq!(oldest.len(), 2);
    assert_eq!(
        (oldest[0].path.as_str(), oldest[0].marker.as_str()),
        ("src/b.rs", "FIXME")
    );
    assert_eq!(oldest[0].age_days, 100);
    assert_eq!(oldest[1].age_days, 90);
    assert_eq!(oldest[0].date, "2023-11-14");
}
