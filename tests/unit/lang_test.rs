use codebase_stats::lang_test::is_test_file;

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
