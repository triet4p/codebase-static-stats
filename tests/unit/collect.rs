use codebase_stats::analysis::aggregate::totals;
use codebase_stats::collect::{
    merged_report, FileStat, MultiReport, RepoFailure, RepoScan, ScanReport,
};
use std::path::PathBuf;

fn file(rel: &str, lang: &str, code: u32) -> FileStat {
    FileStat {
        rel_path: rel.to_string(),
        lang: lang.to_string(),
        ext: ".rs".to_string(),
        bytes: 100,
        lines: code,
        code,
        blank: 0,
        comment: 0,
        markers: [0; 4],
        long_lines: 0,
        max_line_len: 10,
        no_trailing_newline: false,
        modified: None,
        top_dir: "src".to_string(),
        hash: 0,
        is_test: false,
        functions: Vec::new(),
        crlf_lines: 0,
        lf_lines: code,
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

fn report(files: Vec<FileStat>, own: &[&str]) -> ScanReport {
    ScanReport {
        root: PathBuf::from("."),
        files,
        skipped_binary: 1,
        skipped_large: 2,
        skipped_invalid_utf8: 3,
        dependencies: Vec::new(),
        own_packages: own.iter().map(|s| s.to_string()).collect(),
        empty_dirs: vec!["empty".to_string()],
        git: None,
        errors: vec!["boom".to_string()],
    }
}

#[test]
fn merged_report_prefixes_paths_and_sums_totals() {
    let multi = MultiReport {
        repos: vec![
            RepoScan {
                label: "alpha".to_string(),
                source: "alpha".to_string(),
                report: report(vec![file("src/a.rs", "Rust", 10)], &["pkg-a", "shared"]),
            },
            RepoScan {
                label: "beta".to_string(),
                source: "https://github.com/o/beta".to_string(),
                report: report(
                    vec![file("src/a.rs", "Rust", 5), file("main.go", "Go", 7)],
                    &["shared"],
                ),
            },
        ],
        failures: vec![RepoFailure {
            label: "bad".to_string(),
            source: "o/bad".to_string(),
            error: "clone failed".to_string(),
        }],
    };
    let merged = merged_report(&multi);
    let paths: Vec<&str> = merged.files.iter().map(|f| f.rel_path.as_str()).collect();
    assert_eq!(paths, ["alpha/src/a.rs", "beta/main.go", "beta/src/a.rs"]);
    assert!(merged
        .files
        .iter()
        .all(|f| f.top_dir == "alpha" || f.top_dir == "beta"));
    let (_, code, _, _, bytes) = totals(&merged.files);
    assert_eq!(code, 22);
    assert_eq!(bytes, 300);
    assert_eq!(merged.files.len(), 3);
    assert_eq!(merged.skipped_binary, 2);
    assert_eq!(merged.skipped_large, 4);
    assert_eq!(merged.own_packages, ["pkg-a", "shared"]);
    assert_eq!(merged.empty_dirs, ["alpha/empty", "beta/empty"]);
    assert_eq!(merged.errors.len(), 2);
    assert!(merged.root.to_string_lossy().contains("multiple"));
}
