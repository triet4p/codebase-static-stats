//! End-to-end: run the built binary on a small fixture tree and check the
//! reports. Fixture lives under `.tmp-test-scan/` in the package root.

use std::path::PathBuf;
use std::process::Command;

fn fixture(name: &str) -> PathBuf {
    let dir = PathBuf::from(format!(".tmp-test-{name}-scan"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("src/main.rs"),
        "fn main() {}\n\npub fn helper(x: i32) -> i32 {\n    x + 1\n}\n\n// TODO: ship it\nlet x = 1; // trail\n",
    )
    .unwrap();
    std::fs::write(dir.join("src/lib.rs"), "# comment\nx = 1\n").unwrap();
    // Byte-identical duplicate of lib.rs (different name, same language).
    std::fs::write(dir.join("src/copy.rs"), "# comment\nx = 1\n").unwrap();
    std::fs::write(dir.join("app.py"), "# py comment\nprint('hi')  # TODO py\n").unwrap();
    std::fs::write(
        dir.join("src/main_test.rs"),
        "#[test]\nfn it_works() {\n    assert_eq!(1, 1);\n}\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"fixture\"\nversion = \"0.1.0\"\n\n[dependencies]\nserde = \"1\"\n",
    )
    .unwrap();
    std::fs::write(dir.join("blob.bin"), [0u8, 159, 146, 150]).unwrap();
    std::fs::write(dir.join(".gitignore"), "ignored.txt\n").unwrap();
    std::fs::write(dir.join("ignored.txt"), "secret\n").unwrap();
    dir
}

#[test]
fn text_report_counts_languages_and_markers() {
    let dir = fixture("text");
    let out = Command::new(env!("CARGO_BIN_EXE_codebase-stats"))
        .arg(&dir)
        .args(["--format", "text"])
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("Rust"), "missing Rust row\n{text}");
    assert!(text.contains("Python"), "missing Python row\n{text}");
    assert!(
        text.contains("Duplicate groups"),
        "missing duplicates\n{text}"
    );
    assert!(
        !text.contains("ignored.txt"),
        "gitignored file leaked\n{text}"
    );
    assert!(text.contains("Test vs prod"), "missing test ratio\n{text}");
    assert!(text.contains("Functions"), "missing functions\n{text}");
    assert!(
        text.contains("Dependencies (1)"),
        "missing dependencies\n{text}"
    );
    assert!(text.contains("serde"), "missing serde dep\n{text}");
}

#[test]
fn json_and_html_reports_are_written() {
    let dir = fixture("jsonhtml");
    let bin = env!("CARGO_BIN_EXE_codebase-stats");

    let json_path = dir.join("out.json");
    let out = Command::new(bin)
        .arg(&dir)
        .args(["--format", "json", "--no-open", "-o"])
        .arg(&json_path)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let json = std::fs::read_to_string(&json_path).unwrap();
    assert!(json.contains("\"Rust\""), "json\n{json}");
    assert!(json.contains("\"todo\": 2"), "json markers\n{json}");
    assert!(json.contains("\"test_ratio\""), "json test ratio\n{json}");
    assert!(json.contains("\"test_code\": 4"), "json test code\n{json}");
    assert!(json.contains("it_works"), "json functions\n{json}");
    assert!(
        json.contains("\"name\": \"serde\""),
        "json dependencies\n{json}"
    );
    // The JSON output file itself must not be counted on a re-run.
    let out2 = Command::new(bin)
        .arg(&dir)
        .args(["--format", "json", "--no-open", "-o"])
        .arg(&json_path)
        .output()
        .unwrap();
    assert!(out2.status.success());
    let json2 = std::fs::read_to_string(&json_path).unwrap();
    assert!(
        json2.contains("\"files\": 6"),
        "re-run must exclude its own output\n{json2}"
    );

    let html_path = dir.join("out.html");
    let out3 = Command::new(bin)
        .arg(&dir)
        .args(["--no-open", "-o"])
        .arg(&html_path)
        .output()
        .unwrap();
    assert!(out3.status.success());
    let html = std::fs::read_to_string(&html_path).unwrap();
    assert!(html.contains("<title>Codebase stats</title>"));
    assert!(html.contains("By language"));
    assert!(html.contains("Duplicate files"));
    assert!(html.contains("role=\"tablist\""), "html tabs\n{html}");
    assert!(html.contains("data-theme-set"), "html theme toggle\n{html}");
    assert!(
        html.contains("Functions &amp; tests"),
        "html functions tab\n{html}"
    );
    assert!(
        html.contains("Dependencies"),
        "html dependencies tab\n{html}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}
