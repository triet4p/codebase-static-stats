use codebase_stats::analysis::lines::{analyze_text, normalized_lines_type2, TextStats};
use codebase_stats::collect::LONG_LINE_LIMIT;
use codebase_stats::languages::detect;
use std::path::Path;

fn count(src: &str, file: &str) -> TextStats {
    analyze_text(src, detect(Path::new(file)))
}

#[test]
fn counts_code_blank_and_line_comments() {
    let st = count("fn main() {}\n\n// hi\nlet x = 1; // trail\n", "a.rs");
    assert_eq!((st.lines, st.code, st.blank, st.comment), (4, 2, 1, 1));
}

#[test]
fn counts_block_comments_across_lines() {
    let st = count("/* a\nb */\nlet x = 1;\n", "a.rs");
    assert_eq!((st.code, st.comment), (1, 2));
    let st = count("/* one-liner */\nlet x = 1;\n", "a.rs");
    assert_eq!((st.code, st.comment), (1, 1));
}

#[test]
fn finds_markers_case_insensitively() {
    let st = count("// todo: fix\n// FIXME now\ncode\n", "a.rs");
    assert_eq!(st.markers, [1, 1, 0, 0]);
}

#[test]
fn flags_long_lines() {
    let long = "x".repeat(LONG_LINE_LIMIT + 1);
    let st = count(&format!("{long}\n"), "a.rs");
    assert_eq!(st.long_lines, 1);
    assert_eq!(st.max_line_len, LONG_LINE_LIMIT + 1);
}

#[test]
fn detects_rust_functions_and_spans() {
    let src = "pub async fn first() {\n    let x = 1;\n}\n\nfn second(a: i32) -> i32 {\n    a\n}\n";
    let st = count(src, "a.rs");
    let names: Vec<(&str, u32)> = st
        .functions
        .iter()
        .map(|f| (f.name.as_str(), f.len_lines))
        .collect();
    assert_eq!(names, [("first", 3), ("second", 3)]);
    assert_eq!(st.functions[1].start_line, 5);
}

#[test]
fn detects_go_receiver_and_python_defs() {
    let go = count("func (s *Server) Handle() {\n}\nfunc main() {}\n", "a.go");
    let names: Vec<&str> = go.functions.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["Handle", "main"]);

    let py = count(
        "def outer():\n    def inner():\n        return 1\n    return inner\n",
        "a.py",
    );
    let names: Vec<&str> = py.functions.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["outer", "inner"]);
}

#[test]
fn detects_c_style_and_arrow_functions_but_not_control_blocks() {
    let java = count(
        "public class A {\n    public void run() {\n        if (true) {\n        }\n    }\n}\n",
        "A.java",
    );
    let names: Vec<&str> = java.functions.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["run"]);

    let js = count(
        "const add = (a, b) => a + b;\nconst g = function named() { return 1; };\n",
        "a.js",
    );
    let names: Vec<&str> = js.functions.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["add", "named"]);
}

#[test]
fn counts_eol_styles_and_indent() {
    let crlf = count("a\r\nb\r\n", "a.txt");
    assert_eq!((crlf.crlf_lines, crlf.lf_lines), (2, 0));

    let mixed = count("a\r\nb\n\tc\n  d\n", "a.txt");
    assert_eq!((mixed.crlf_lines, mixed.lf_lines), (1, 3));
    assert_eq!((mixed.tab_lines, mixed.space_lines), (1, 1));
}

#[test]
fn estimates_complexity_doc_and_public_api() {
    let src = "/// Adds things.\npub fn add(a: i32, b: i32) -> i32 {\n    if a > b && b > 0 {\n        return a;\n    }\n    for i in 0..10 {\n        let _ = i;\n    }\n    a + b\n}\nfn helper(x: bool) -> i32 {\n    if x { 1 } else { 0 }\n}\n";
    let st = count(src, "a.rs");
    let add = st.functions.iter().find(|f| f.name == "add").unwrap();
    assert!(add.has_doc);
    assert!(add.is_public);
    // Branches: if + && + for = 3, complexity = 1 + 3.
    assert_eq!(add.complexity, 4);
    let helper = st.functions.iter().find(|f| f.name == "helper").unwrap();
    assert!(!helper.has_doc);
    assert!(!helper.is_public);
    assert_eq!(helper.complexity, 2);
}

#[test]
fn counts_asserts_and_license_header() {
    let st = count(
        "// Copyright 2026 Example\n// SPDX-License-Identifier: MIT\nfn t() { assert_eq!(value, 1); }\n",
        "a.rs",
    );
    assert!(st.has_license);
    assert_eq!(st.asserts, 1);
    let no = count("fn t() {}\n", "a.rs");
    assert!(!no.has_license);
    assert_eq!(no.asserts, 0);
}

#[test]
fn type2_normalization_erases_renames_literals_and_numbers() {
    let a = "let total = compute_value(alpha, 41);\nlet label = \"hello\";\nlet other = total + beta * 2;\n";
    let b = "let sum = calculate_gamma(delta, 99);\nlet title = \"bye\";\nlet result = sum + epsilon * 7;\n";
    let na = normalized_lines_type2(a, detect(Path::new("a.rs")));
    let nb = normalized_lines_type2(b, detect(Path::new("b.rs")));
    assert_eq!(na, nb);
    assert!(na[0].contains("NUM") && !na[0].contains("compute_value"));
    assert!(na[1].contains("STR"));
}
