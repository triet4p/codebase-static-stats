use codebase_stats::collect::FileStat;
use codebase_stats::languages::{detect, test_gaps};
use std::path::Path;

#[test]
fn detects_by_extension_case_insensitively() {
    assert_eq!(detect(Path::new("a/b/Main.RS")).name, "Rust");
    assert_eq!(detect(Path::new("x.test.tsx")).name, "TypeScript");
    assert_eq!(detect(Path::new("noext.bin")).name, "Other");
}

#[test]
fn special_filenames_win() {
    assert_eq!(detect(Path::new("Dockerfile")).name, "Dockerfile");
    assert_eq!(detect(Path::new("dir/Makefile")).name, "Makefile");
    assert_eq!(detect(Path::new("CMakeLists.txt")).name, "CMake");
    assert_eq!(detect(Path::new("Cargo.lock")).name, "Lockfile");
}

use codebase_stats::languages::is_test_file;

#[test]
fn detects_test_directories() {
    assert!(is_test_file("tests/foo.rs"));
    assert!(is_test_file("src/__tests__/a.spec.ts"));
    assert!(is_test_file("crates/x/test/helper.py"));
    assert!(!is_test_file("src/testdata/input.txt"));
}

#[test]
fn detects_test_file_names() {
    assert!(is_test_file("src/main_test.go"));
    assert!(is_test_file("src/lib_test.rs"));
    assert!(is_test_file("tests.rs"));
    assert!(is_test_file("foo.test.ts"));
    assert!(is_test_file("foo.spec.js"));
    assert!(is_test_file("test_utils.py"));
    assert!(is_test_file("src/test-helpers.ts"));
}

#[test]
fn does_not_flag_similar_production_names() {
    assert!(!is_test_file("src/main.rs"));
    assert!(!is_test_file("src/latest.rs"));
    assert!(!is_test_file("src/contest.py"));
    assert!(!is_test_file("src/testing_utils.rs"));
}

fn gap_file(rel: &str, lang: &str, is_test: bool, asserts: u32) -> FileStat {
    FileStat {
        rel_path: rel.to_string(),
        lang: lang.to_string(),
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
        top_dir: rel
            .split('/')
            .next()
            .filter(|_| rel.contains('/'))
            .unwrap_or("(root)")
            .to_string(),
        hash: 0,
        is_test,
        functions: Vec::new(),
        crlf_lines: 0,
        lf_lines: 0,
        tab_lines: 0,
        space_lines: 0,
        clone_shingles: Vec::new(),
        clone_lines: 0,
        clone_shingles_type2: Vec::new(),
        asserts,
        has_license: false,
        is_generated: false,
        is_minified: false,
        has_bom: false,
        imports: Vec::new(),
    }
}

#[test]
fn test_gaps_pairs_by_core_name_and_parent() {
    let files = vec![
        gap_file("src/foo.rs", "Rust", false, 0),
        gap_file("src/foo_test.rs", "Rust", true, 2),
        gap_file("src/pkg/bar.rs", "Rust", false, 0),
        gap_file("tests/pkg/bar_test.rs", "Rust", true, 1),
        gap_file("src/analysis/lines.rs", "Rust", false, 0),
        gap_file("tests/unit/analysis/lines.rs", "Rust", true, 1),
        gap_file("src/baz.rs", "Rust", false, 0),
        gap_file("src/latest.rs", "Rust", false, 0),
        gap_file("src/main.rs", "Rust", false, 0),
        gap_file("tests/empty_test.rs", "Rust", true, 0),
    ];
    let gaps = test_gaps(&files);
    assert_eq!(gaps.prod_without_test, ["src/baz.rs", "src/latest.rs"]);
    assert_eq!(gaps.tests_without_assert, ["tests/empty_test.rs"]);
}
