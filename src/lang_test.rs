//! Heuristic test-file detection from the relative path, used for the
//! test-vs-production LOC ratio. Conventions only — a file the project
//! calls production code under `tests/` will count as test.

const TEST_DIRS: [&str; 6] = ["test", "tests", "__tests__", "spec", "specs", "testing"];

/// True when any path segment is a test directory, or the file name
/// follows a common test naming convention (`test_*.rs`, `*.test.ts`,
/// `*_test.go`, `*.spec.js`, ...).
pub fn is_test_file(rel_path: &str) -> bool {
    let lower = rel_path.to_ascii_lowercase().replace('\\', "/");
    let segments: Vec<&str> = lower.split('/').collect();
    if segments[..segments.len().saturating_sub(1)]
        .iter()
        .any(|s| TEST_DIRS.contains(s))
    {
        return true;
    }
    let file = segments.last().copied().unwrap_or("");
    let stem = file.rsplit_once('.').map(|(s, _)| s).unwrap_or(file);
    file.starts_with("test_")
        || file.starts_with("test-")
        || file.starts_with("test.")
        || stem == "test"
        || stem == "tests"
        || stem.ends_with("_test")
        || stem.ends_with("_tests")
        || stem.ends_with(".test")
        || stem.ends_with("_spec")
        || stem.ends_with(".spec")
}
