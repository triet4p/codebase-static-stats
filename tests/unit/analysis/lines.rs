use codebase_stats::analysis::lines::{analyze_text, TextStats};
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
