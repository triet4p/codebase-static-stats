use codebase_stats::analysis::aggregate::{eol_stats, function_stats, test_ratio};
use codebase_stats::analysis::lines::FnSpan;
use codebase_stats::collect::FileStat;

fn file(rel: &str, is_test: bool, code: u32) -> FileStat {
    FileStat {
        rel_path: rel.to_string(),
        lang: "Rust".to_string(),
        ext: ".rs".to_string(),
        bytes: 0,
        lines: code,
        code,
        blank: 0,
        comment: 0,
        markers: [0; 4],
        long_lines: 0,
        max_line_len: 0,
        no_trailing_newline: false,
        modified: None,
        top_dir: "src".to_string(),
        hash: 0,
        is_test,
        functions: Vec::new(),
        crlf_lines: 0,
        lf_lines: 0,
        tab_lines: 0,
        space_lines: 0,
        clone_shingles: Vec::new(),
        clone_lines: 0,
        imports: Vec::new(),
    }
}

#[test]
fn splits_test_and_prod_code() {
    let files = vec![
        file("src/main.rs", false, 100),
        file("tests/main.rs", true, 30),
        file("src/lib.rs", false, 10),
    ];
    let r = test_ratio(&files);
    assert_eq!(
        (r.prod_files, r.test_files, r.prod_code, r.test_code),
        (2, 1, 110, 30)
    );
    assert!((r.test_share_pct() - 300.0 / 14.0).abs() < 0.01);
}

#[test]
fn summarizes_function_lengths() {
    let mut a = file("a.rs", false, 0);
    a.functions = vec![
        FnSpan {
            name: "x".into(),
            start_line: 1,
            len_lines: 10,
        },
        FnSpan {
            name: "y".into(),
            start_line: 12,
            len_lines: 60,
        },
        FnSpan {
            name: "z".into(),
            start_line: 80,
            len_lines: 120,
        },
    ];
    let s = function_stats(&[a]);
    assert_eq!(s.total, 3);
    assert_eq!(s.median_len, 60);
    assert_eq!(s.max_len, 120);
    assert_eq!((s.over_50, s.over_100), (2, 1));
}

#[test]
fn counts_mixed_eol_files() {
    let mut a = file("a.rs", false, 0);
    a.crlf_lines = 2;
    a.lf_lines = 1;
    a.tab_lines = 3;
    let mut b = file("b.rs", false, 0);
    b.lf_lines = 5;
    let s = eol_stats(&[a, b]);
    assert_eq!((s.mixed_files, s.lf_files, s.crlf_files), (1, 1, 0));
    assert_eq!(s.tab_files, 1);
}
