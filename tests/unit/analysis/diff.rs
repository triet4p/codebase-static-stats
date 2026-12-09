use codebase_stats::analysis::diff::{
    diff, evaluate_fail_rules, parse_fail_rules, snapshot_from_json, LangSnap, Snapshot,
};
use std::collections::BTreeMap;

fn snap() -> Snapshot {
    Snapshot {
        root: "repo".to_string(),
        files: 10,
        lines: 1000,
        code: 800,
        blank: 100,
        comment: 100,
        bytes: 4096,
        markers: [3, 1, 0, 0],
        languages: BTreeMap::from([(
            "Rust".to_string(),
            LangSnap {
                files: 6,
                code: 500,
            },
        )]),
        clones: 2,
        file_cycles: 0,
        package_cycles: 0,
        max_file_code: 300,
        max_function_len: 80,
        hotspots: BTreeMap::from([("src/main.rs".to_string(), 50)]),
    }
}

#[test]
fn parses_baseline_json_snapshot() {
    let json = r#"{
      "root": "repo",
      "totals": {"files": 10, "lines": 1000, "code": 800, "blank": 100, "comment": 100, "bytes": 4096,
                 "markers": {"todo": 3, "fixme": 1, "hack": 0, "xxx": 2}},
      "languages": [{"name": "Rust", "files": 6, "lines": 700, "code": 500, "blank": 0, "comment": 0, "bytes": 0, "markers": 0, "test_files": 0, "test_code": 0}],
      "largest_files": [{"path": "src/main.rs", "language": "Rust", "bytes": 9, "lines": 350, "code": 300}],
      "functions": {"total": 9, "avg_len": 1.0, "median_len": 1, "max_len": 80, "over_50": 0, "over_100": 0, "longest": []},
      "git": {"commits": 4, "contributors": [], "hotspots": [{"path": "src/main.rs", "churn": 50}]},
      "clones": [{"file_a": "a.rs"}, {"file_b": "b.rs"}],
      "imports": {"internal_edges": 3, "external_imports": 0, "cycles": [["a.rs", "b.rs"]], "package_cycles": []}
    }"#;
    let s = snapshot_from_json(json).unwrap();
    assert_eq!(s.root, "repo");
    assert_eq!((s.files, s.code, s.bytes), (10, 800, 4096));
    assert_eq!(s.markers, [3, 1, 0, 2]);
    assert_eq!(s.marker_total(), 6);
    assert_eq!(s.languages["Rust"].code, 500);
    assert_eq!(s.clones, 2);
    assert_eq!(s.file_cycles, 1);
    assert_eq!(s.max_file_code, 300);
    assert_eq!(s.max_function_len, 80);
    assert_eq!(s.hotspots["src/main.rs"], 50);
    assert!(snapshot_from_json("{}").is_err());
    assert!(snapshot_from_json("{not json").is_err());
}

#[test]
fn diff_reports_deltas_languages_and_new_hotspots() {
    let mut base = snap();
    base.languages.insert(
        "Python".to_string(),
        LangSnap {
            files: 4,
            code: 300,
        },
    );
    let mut cur = snap();
    cur.files = 12;
    cur.code = 850;
    cur.file_cycles = 1;
    cur.markers = [5, 1, 0, 0];
    cur.hotspots.insert("src/new.rs".to_string(), 70);
    cur.languages.get_mut("Rust").unwrap().code = 650;
    cur.languages.remove("Python");

    let d = diff(&base, &cur);
    assert_eq!(
        (d.files.baseline, d.files.current, d.files.delta()),
        (10, 12, 2)
    );
    assert_eq!(d.code.delta(), 50);
    assert_eq!(d.file_cycles.delta(), 1);
    assert_eq!(d.markers_total.delta(), 2);
    assert_eq!(d.markers[0].delta(), 2);
    // Sorted by absolute code delta: Python (-300) before Rust (+150).
    assert_eq!(d.languages[0].name, "Python");
    assert_eq!(d.languages[0].delta_code(), -300);
    assert_eq!(d.languages[1].name, "Rust");
    assert_eq!(d.languages[1].delta_code(), 150);
    let new_hot = d.hotspots.iter().find(|h| h.path == "src/new.rs").unwrap();
    assert!(new_hot.is_new);
    assert_eq!(
        (new_hot.baseline, new_hot.current, new_hot.delta()),
        (0, 70, 70)
    );
    let old_hot = d.hotspots.iter().find(|h| h.path == "src/main.rs").unwrap();
    assert!(!old_hot.is_new);
    assert_eq!(old_hot.delta(), 0);
}

#[test]
fn fail_rules_parse_and_evaluate() {
    let rules =
        parse_fail_rules(&["cycles>0".to_string(), "markers>=10".to_string()], false).unwrap();
    let mut cur = snap();
    assert!(evaluate_fail_rules(&rules, &cur, None).is_empty());
    cur.file_cycles = 2;
    let hit = evaluate_fail_rules(&rules, &cur, None);
    assert_eq!(hit.len(), 1);
    assert!(hit[0].contains("cycles>0"));

    // Special rules need a baseline.
    assert!(parse_fail_rules(&["markers_increased".to_string()], false).is_err());
    let special = parse_fail_rules(&["markers_increased".to_string()], true).unwrap();
    let base = snap();
    let mut grown = snap();
    grown.markers[0] += 1;
    let d = diff(&base, &grown);
    assert_eq!(evaluate_fail_rules(&special, &grown, Some(&d)).len(), 1);
    assert!(evaluate_fail_rules(&special, &base, Some(&d)).len() == 1); // delta-based, who: grown vs base

    assert!(parse_fail_rules(&["nope>3".to_string()], true).is_err());
    assert!(parse_fail_rules(&["cycles>>3".to_string()], true).is_err());
    assert!(parse_fail_rules(&["cycles".to_string()], true).is_err());
}
