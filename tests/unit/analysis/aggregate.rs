use codebase_stats::analysis::aggregate::{
    bom_files, case_collisions, eol_stats, function_stats, generated_files, license_stats,
    minified_files, most_complex_functions, test_ratio, top_public_files,
};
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
        clone_shingles_type2: Vec::new(),
        asserts: 0,
        has_license: false,
        is_generated: false,
        is_minified: false,
        has_bom: false,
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
            complexity: 1,
            has_doc: true,
            is_public: true,
        },
        FnSpan {
            name: "y".into(),
            start_line: 12,
            len_lines: 60,
            complexity: 12,
            has_doc: false,
            is_public: false,
        },
        FnSpan {
            name: "z".into(),
            start_line: 80,
            len_lines: 120,
            complexity: 3,
            has_doc: false,
            is_public: true,
        },
    ];
    let s = function_stats(&[a.clone()]);
    assert_eq!(s.total, 3);
    assert_eq!(s.median_len, 60);
    assert_eq!(s.max_len, 120);
    assert_eq!((s.over_50, s.over_100), (2, 1));
    assert_eq!(s.documented, 1);
    assert_eq!(s.public_total, 2);
    assert_eq!(s.max_complexity, 12);
    assert_eq!(s.complex_over_10, 1);
    assert!((s.avg_complexity - 16.0 / 3.0).abs() < 0.01);
    let complex = most_complex_functions(&[a.clone()], 5);
    assert_eq!(complex[0].1, "y");
    assert_eq!(complex[0].4, 12);
    assert_eq!(top_public_files(&[a], 5), [("a.rs".to_string(), 2)]);
}

#[test]
fn counts_license_headers() {
    let mut a = file("a.rs", false, 10);
    a.has_license = true;
    let b = file("b.rs", false, 10);
    let s = license_stats(&[a, b]);
    assert_eq!((s.with_header, s.total), (1, 2));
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

#[test]
fn crosscheck_flags_unused_declared_and_missing_imported_deps() {
    use codebase_stats::analysis::manifest::Dep;
    let dep = |ecosystem: &str, name: &str| Dep {
        ecosystem: ecosystem.to_string(),
        name: name.to_string(),
        kind: "dependencies".to_string(),
    };
    let mut rs = file("src/main.rs", false, 1);
    rs.lang = "Rust".to_string();
    rs.imports = vec![
        "serde::Serialize".to_string(),
        "codebase_stats::analysis::git".to_string(),
        "std::collections::HashMap".to_string(),
        "totally_missing::X".to_string(),
    ];
    let mut js = file("src/app.js", false, 1);
    js.lang = "JavaScript".to_string();
    js.ext = ".js".to_string();
    js.imports = vec![
        "react".to_string(),
        "lodash/debounce".to_string(),
        "node:fs".to_string(),
        "./local".to_string(),
    ];
    let mut py = file("src/app.py", false, 1);
    py.lang = "Python".to_string();
    py.ext = ".py".to_string();
    py.imports = vec![
        "requests".to_string(),
        "os".to_string(),
        "unknown_pkg".to_string(),
    ];
    let mut go = file("src/main.go", false, 1);
    go.lang = "Go".to_string();
    go.ext = ".go".to_string();
    go.imports = vec![
        "github.com/foo/bar/baz".to_string(),
        "github.com/nope/lib".to_string(),
        "fmt".to_string(),
    ];
    let files = vec![rs, js, py, go];
    let deps = vec![
        dep("cargo", "serde"),
        dep("cargo", "unused-crate"),
        dep("npm", "react"),
        dep("npm", "moment"),
        dep("pip", "Requests"),
        dep("pip", "unused-pkg"),
        dep("go", "github.com/foo/bar"),
        dep("go", "github.com/unused/lib"),
    ];
    let cross = codebase_stats::analysis::aggregate::dependency_crosscheck(
        &files,
        &deps,
        &["codebase-stats".to_string()],
    );
    let names = |v: &[Dep]| -> Vec<String> {
        v.iter()
            .map(|d| format!("{}/{}", d.ecosystem, d.name))
            .collect()
    };
    assert_eq!(
        names(&cross.unused),
        [
            "cargo/unused-crate",
            "go/github.com/unused/lib",
            "npm/moment",
            "pip/unused-pkg",
        ]
    );
    assert_eq!(
        names(&cross.missing),
        [
            "cargo/totally-missing",
            "go/github.com/nope/lib",
            "npm/lodash",
            "pip/unknown-pkg",
        ]
    );
}

#[test]
fn lists_generated_minified_bom_and_case_collisions() {
    let mut gen = file("src/gen.rs", false, 1);
    gen.is_generated = true;
    let mut min = file("src/min.js", false, 1);
    min.is_minified = true;
    let mut bom = file("src/bom.rs", false, 1);
    bom.has_bom = true;
    let upper = file("Src/Mixed.rs", false, 1);
    let lower = file("src/mixed.rs", false, 1);
    let plain = file("src/plain.rs", false, 1);
    let files = vec![gen, min, bom, upper, lower, plain];
    assert_eq!(generated_files(&files), ["src/gen.rs"]);
    assert_eq!(minified_files(&files), ["src/min.js"]);
    assert_eq!(bom_files(&files), ["src/bom.rs"]);
    assert_eq!(
        case_collisions(&files),
        [(
            "src/mixed.rs".to_string(),
            vec!["Src/Mixed.rs".to_string(), "src/mixed.rs".to_string()]
        )]
    );
}
