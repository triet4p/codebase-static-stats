use codebase_stats::analysis::clones::{clone_pairs, shingles};
use codebase_stats::analysis::lines::{normalized_lines, normalized_lines_type2};
use codebase_stats::collect::FileStat;
use codebase_stats::languages::detect;
use std::path::Path;

fn file(rel: &str, norm: &[&str]) -> FileStat {
    let owned: Vec<String> = norm.iter().map(|s| s.to_string()).collect();
    FileStat {
        rel_path: rel.to_string(),
        lang: "Rust".to_string(),
        ext: ".rs".to_string(),
        bytes: 0,
        lines: norm.len() as u32,
        code: norm.len() as u32,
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
        clone_shingles: shingles(&owned),
        clone_lines: norm.len() as u32,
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
fn normalized_lines_drop_comments_blanks_and_collapse_space() {
    let src = "// header\n\nlet   x = 1;\n/* block\ncomment */\nlet y = 2; // trail stays code\n";
    let got = normalized_lines(src, detect(Path::new("a.rs")));
    assert_eq!(got, ["let x = 1;", "let y = 2; // trail stays code"]);
}

#[test]
fn shingles_need_five_lines_and_dedup() {
    assert!(shingles(&[]).is_empty());
    let four: Vec<String> = (0..4).map(|i| format!("l{i}")).collect();
    assert!(shingles(&four).is_empty());
    let six: Vec<String> = (0..6).map(|i| format!("l{i}")).collect();
    assert_eq!(shingles(&six).len(), 2);
    let repeated = vec!["same".to_string(); 8];
    assert_eq!(shingles(&repeated).len(), 1);
}

#[test]
fn finds_shared_block_between_two_files_only() {
    let shared = ["s1", "s2", "s3", "s4", "s5", "s6", "s7"];
    let mut a = vec!["a1", "a2"];
    a.extend(shared);
    let mut b = vec!["b1"];
    b.extend(shared);
    b.push("b2");
    let files = vec![
        file("a.rs", &a),
        file("b.rs", &b),
        file(
            "c.rs",
            &["c1", "c2", "c3", "c4", "c5", "c6", "c7", "c8", "c9"],
        ),
        file("tiny.rs", &["t1", "t2", "t3", "t4"]),
    ];
    let pairs = clone_pairs(&files, 10);
    assert_eq!(pairs.len(), 1);
    assert_eq!(
        (pairs[0].file_a.as_str(), pairs[0].file_b.as_str()),
        ("a.rs", "b.rs")
    );
    assert_eq!(pairs[0].shared_shingles, 3);
    assert_eq!(pairs[0].est_lines, 7);
    assert!(pairs[0].containment_pct > 50.0);
}

#[test]
fn type2_pairs_match_renamed_copies() {
    let a_src = "let alpha = compute(first_value);\nlet beta = process(alpha, 10);\nlet gamma = finish(beta);\nlet delta = report(gamma);\nlet epsilon = total(delta);\nlet zeta = done(epsilon);\n";
    let b_src = "let one = calculate(second_value);\nlet two = handle(one, 99);\nlet three = complete(two);\nlet four = emit(three);\nlet five = aggregate(four);\nlet six = conclude(five);\n";
    let na = normalized_lines(a_src, detect(Path::new("a.rs")));
    let nb = normalized_lines(b_src, detect(Path::new("b.rs")));
    let ra: Vec<&str> = na.iter().map(|s| s.as_str()).collect();
    let rb: Vec<&str> = nb.iter().map(|s| s.as_str()).collect();
    let mut fa = file("a.rs", &ra);
    let mut fb = file("b.rs", &rb);
    fa.clone_shingles_type2 = shingles(&normalized_lines_type2(a_src, detect(Path::new("a.rs"))));
    fb.clone_shingles_type2 = shingles(&normalized_lines_type2(b_src, detect(Path::new("b.rs"))));
    let files = vec![fa, fb];
    assert!(clone_pairs(&files, 10).is_empty());
    let pairs = codebase_stats::analysis::clones::clone_pairs_type2(&files, 10);
    assert_eq!(pairs.len(), 1);
    assert_eq!(
        (pairs[0].file_a.as_str(), pairs[0].file_b.as_str()),
        ("a.rs", "b.rs")
    );
}
