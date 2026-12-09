use codebase_stats::analysis::imports::build_graph;
use codebase_stats::analysis::packages::package_of;
use codebase_stats::collect::FileStat;

fn file(rel: &str, lang: &str, imports: &[&str]) -> FileStat {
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
        top_dir: "src".to_string(),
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
        imports: imports.iter().map(|s| s.to_string()).collect(),
    }
}

#[test]
fn package_of_uses_nearest_manifest_then_top_level() {
    let files = vec![
        file("crates/a/Cargo.toml", "TOML", &[]),
        file("crates/a/src/lib.rs", "Rust", &[]),
        file("crates/b/package.json", "JSON", &[]),
        file("crates/b/index.js", "JavaScript", &[]),
        file("standalone/x.py", "Python", &[]),
        file("root.rs", "Rust", &[]),
    ];
    assert_eq!(package_of("crates/a/src/lib.rs", &files), "crates/a");
    assert_eq!(package_of("crates/b/index.js", &files), "crates/b");
    assert_eq!(package_of("standalone/x.py", &files), "standalone");
    assert_eq!(package_of("root.rs", &files), "(root)");
}

#[test]
fn graph_reports_package_coupling_and_cycles() {
    let files = vec![
        file("packages/a/package.json", "JSON", &[]),
        file(
            "packages/a/index.js",
            "JavaScript",
            &["./util", "../b/index"],
        ),
        file("packages/a/util.js", "JavaScript", &[]),
        file("packages/b/package.json", "JSON", &[]),
        file("packages/b/index.js", "JavaScript", &["../a/index"]),
    ];
    assert_eq!(package_of("packages/a/index.js", &files), "packages/a");
    let g = build_graph(&files);
    assert_eq!((g.intra_edges, g.inter_edges), (1, 2));
    assert!((g.inter_ratio() - 2.0 / 3.0).abs() < 0.001);
    let a = g.packages.iter().find(|p| p.name == "packages/a").unwrap();
    assert_eq!((a.files, a.intra, a.inter_out, a.inter_in), (3, 1, 1, 1));
    assert_eq!((a.ca, a.ce), (1, 1));
    assert!((a.instability() - 0.5).abs() < 0.001);
    let b = g.packages.iter().find(|p| p.name == "packages/b").unwrap();
    assert_eq!((b.files, b.intra, b.inter_out, b.inter_in), (2, 0, 1, 1));
    assert_eq!(
        g.package_pairs(10),
        [
            ("packages/a".to_string(), "packages/b".to_string(), 1),
            ("packages/b".to_string(), "packages/a".to_string(), 1),
        ]
    );
    assert_eq!(
        g.bidirectional_package_pairs(),
        [("packages/a".to_string(), "packages/b".to_string(), 1, 1)]
    );
    assert_eq!(
        g.package_cycles,
        [vec!["packages/a".to_string(), "packages/b".to_string()]]
    );
    assert!(g
        .package_matrix
        .contains(&("packages/a".to_string(), "packages/a".to_string(), 1)));
}
