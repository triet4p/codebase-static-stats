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
    // Near-clones: same 6-line block inside different functions.
    std::fs::write(
        dir.join("src/dup_a.rs"),
        "pub fn dup_a() -> i32 {\n    let alpha = compute_value(41);\n    let beta = alpha + 1;\n    let gamma = beta * 2;\n    let delta = gamma - 3;\n    let epsilon = delta + 4;\n    let zeta = epsilon * 5;\n    zeta\n}\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("src/dup_b.rs"),
        "pub fn dup_b() -> i32 {\n    let alpha = compute_value(41);\n    let beta = alpha + 1;\n    let gamma = beta * 2;\n    let delta = gamma - 3;\n    let epsilon = delta + 4;\n    let zeta = epsilon * 5;\n    zeta\n}\n",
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
    assert!(text.contains("Clone blocks"), "missing clones\n{text}");
    assert!(
        text.contains("dup_a.rs"),
        "missing clone pair files\n{text}"
    );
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
        json2.contains("\"files\": 8"),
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
    assert!(html.contains("Clone pairs"), "html clones\n{html}");
    assert!(html.contains("Git hotspots"), "html git hotspots\n{html}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn git_history_is_collected_from_a_real_repo() {
    let git_ok = Command::new("git")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !git_ok {
        return;
    }
    let dir = fixture("gitrepo");
    let run_git = |args: &[&str]| {
        let out = Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    run_git(&["init", "-q"]);
    run_git(&["config", "user.email", "test@example.com"]);
    run_git(&["config", "user.name", "Fixture"]);
    run_git(&["add", "."]);
    run_git(&["commit", "-q", "-m", "one"]);
    std::fs::write(
        dir.join("src/main.rs"),
        "fn main() {}\n\npub fn helper(x: i32) -> i32 {\n    x + 1\n}\n\n// TODO: ship it\nlet x = 1; // trail\n// second commit\n",
    )
    .unwrap();
    run_git(&["add", "."]);
    run_git(&["commit", "-q", "-m", "two"]);

    let bin = env!("CARGO_BIN_EXE_codebase-stats");
    let json_path = dir.join("out.json");
    let out = Command::new(bin)
        .arg(&dir)
        .args(["--format", "json", "--no-open", "-o"])
        .arg(&json_path)
        .output()
        .unwrap();
    assert!(out.status.success(), "binary failed");
    let json = std::fs::read_to_string(&json_path).unwrap();
    assert!(json.contains("\"commits\": 2"), "git commits\n{json}");
    assert!(
        json.contains("\"Fixture\": 2") || json.contains("\"name\": \"Fixture\""),
        "contributors\n{json}"
    );
    assert!(
        json.contains("\"path\": \"src/main.rs\""),
        "hotspot path\n{json}"
    );
    assert!(json.contains("\"clones\": [{"), "clones present\n{json}");

    let out = Command::new(bin)
        .arg(&dir)
        .args(["--format", "text"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("Git history"), "text git section\n{text}");
    assert!(text.contains("Hotspots"), "text hotspots\n{text}");

    let html_path = dir.join("out.html");
    let out = Command::new(bin)
        .arg(&dir)
        .args(["--no-open", "-o"])
        .arg(&html_path)
        .output()
        .unwrap();
    assert!(out.status.success());
    let html = std::fs::read_to_string(&html_path).unwrap();
    assert!(html.contains("Git hotspots"), "html git card");
    assert!(html.contains("Clone pairs"), "html clone card");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn import_cycle_is_reported_in_all_formats() {
    let dir = fixture("imports");
    std::fs::write(
        dir.join("src/graph_a.rs"),
        "use crate::graph_b::B;\npub fn a() {}\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("src/graph_b.rs"),
        "use crate::graph_a::A;\nuse std::collections::HashMap;\npub fn b() {}\n",
    )
    .unwrap();

    let bin = env!("CARGO_BIN_EXE_codebase-stats");
    let out = Command::new(bin)
        .arg(&dir)
        .args(["--format", "text"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("Imports & coupling"), "text imports\n{text}");
    assert!(text.contains("Cycles: 1"), "text cycles\n{text}");
    assert!(text.contains("graph_a.rs"), "text cycle files\n{text}");

    let json_path = dir.join("out.json");
    let out = Command::new(bin)
        .arg(&dir)
        .args(["--format", "json", "--no-open", "-o"])
        .arg(&json_path)
        .output()
        .unwrap();
    assert!(out.status.success());
    let json = std::fs::read_to_string(&json_path).unwrap();
    assert!(json.contains("\"imports\""), "json imports\n{json}");
    assert!(
        json.contains("\"cycles\": [[\"src/graph_a.rs\",\"src/graph_b.rs\"]]"),
        "json cycle\n{json}"
    );
    assert!(
        json.contains("\"spec\": \"std::collections::HashMap\""),
        "json external spec\n{json}"
    );

    let html_path = dir.join("out.html");
    let out = Command::new(bin)
        .arg(&dir)
        .args(["--no-open", "-o"])
        .arg(&html_path)
        .output()
        .unwrap();
    assert!(out.status.success());
    let html = std::fs::read_to_string(&html_path).unwrap();
    assert!(html.contains("Import coupling"), "html coupling card");
    assert!(
        html.contains("dependency cycle(s) found"),
        "html cycle warning"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn daily_history_is_reported_in_all_formats() {
    let git_ok = Command::new("git")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !git_ok {
        return;
    }
    let dir = fixture("daily");
    let run_git = |args: &[&str], date: Option<&str>| {
        let mut cmd = Command::new("git");
        cmd.arg("-C").arg(&dir).args(args);
        if let Some(date) = date {
            cmd.env("GIT_AUTHOR_DATE", date)
                .env("GIT_COMMITTER_DATE", date);
        }
        let out = cmd.output().unwrap();
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    run_git(&["init", "-q"], None);
    run_git(&["config", "user.email", "test@example.com"], None);
    run_git(&["config", "user.name", "Fixture"], None);
    run_git(&["add", "."], None);
    run_git(
        &["commit", "-q", "-m", "one"],
        Some("2024-01-01T10:00:00+00:00"),
    );
    std::fs::write(
        dir.join("src/main.rs"),
        "fn main() {}\n\npub fn helper(x: i32) -> i32 {\n    x + 1\n}\n\n// TODO: ship it\nlet x = 1; // trail\n// second commit\n",
    )
    .unwrap();
    run_git(&["add", "."], None);
    run_git(
        &["commit", "-q", "-m", "two"],
        Some("2024-01-01T12:00:00+00:00"),
    );
    std::fs::write(
        dir.join("app.py"),
        "# py comment\nprint('hi')  # TODO py\nprint('again')\n",
    )
    .unwrap();
    run_git(&["add", "."], None);
    run_git(
        &["commit", "-q", "-m", "three"],
        Some("2024-01-03T10:00:00+00:00"),
    );

    let bin = env!("CARGO_BIN_EXE_codebase-stats");
    let json_path = dir.join("out.json");
    let out = Command::new(bin)
        .arg(&dir)
        .args(["--format", "json", "--no-open", "-o"])
        .arg(&json_path)
        .output()
        .unwrap();
    assert!(out.status.success(), "binary failed");
    let json = std::fs::read_to_string(&json_path).unwrap();
    assert!(
        json.contains("\"date\": \"2024-01-01\", \"commits\": 2"),
        "daily jan1\n{json}"
    );
    assert!(
        json.contains("\"date\": \"2024-01-03\", \"commits\": 1"),
        "daily jan3\n{json}"
    );
    assert!(
        json.contains("\"new_file_additions\":"),
        "daily new-file\n{json}"
    );

    let out = Command::new(bin)
        .arg(&dir)
        .args(["--format", "text"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("Daily activity"), "text daily\n{text}");
    assert!(text.contains("2024-01-01"), "text daily date\n{text}");

    let html_path = dir.join("out.html");
    let out = Command::new(bin)
        .arg(&dir)
        .args(["--no-open", "-o"])
        .arg(&html_path)
        .output()
        .unwrap();
    assert!(out.status.success());
    let html = std::fs::read_to_string(&html_path).unwrap();
    assert!(html.contains("id=\"tab-history\""), "html history tab");
    assert!(
        html.contains("Daily additions vs deletions"),
        "html daily chart"
    );
    assert!(html.contains("Latest active days"), "html daily table");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn package_coupling_and_dep_crosscheck_are_reported() {
    let dir = fixture("packages");
    std::fs::create_dir_all(dir.join("packages/a")).unwrap();
    std::fs::create_dir_all(dir.join("packages/b")).unwrap();
    std::fs::write(
        dir.join("packages/a/package.json"),
        "{\"name\": \"a\", \"dependencies\": {\"react\": \"1\", \"moment\": \"1\"}}\n",
    )
    .unwrap();
    std::fs::write(dir.join("packages/b/package.json"), "{\"name\": \"b\"}\n").unwrap();
    std::fs::write(
        dir.join("packages/a/index.js"),
        "import { x } from \"../b/index.js\";\nimport { u } from \"./util.js\";\nimport React from \"react\";\nimport pad from \"left-pad\";\nexport const a = x + u + pad(React);\n",
    )
    .unwrap();
    std::fs::write(dir.join("packages/a/util.js"), "export const u = 1;\n").unwrap();
    std::fs::write(
        dir.join("packages/b/index.js"),
        "import { a } from \"../a/index.js\";\nexport const x = 1;\nexport const y = a;\n",
    )
    .unwrap();

    let bin = env!("CARGO_BIN_EXE_codebase-stats");
    let out = Command::new(bin)
        .arg(&dir)
        .args(["--format", "text"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("Packages:"), "text packages\n{text}");
    assert!(text.contains("pkg packages/a:"), "text pkg a\n{text}");
    assert!(
        text.contains("Package cycles: 1"),
        "text pkg cycles\n{text}"
    );
    assert!(text.contains("moment"), "text unused dep\n{text}");
    assert!(text.contains("left-pad"), "text missing dep\n{text}");

    let json_path = dir.join("out.json");
    let out = Command::new(bin)
        .arg(&dir)
        .args(["--format", "json", "--no-open", "-o"])
        .arg(&json_path)
        .output()
        .unwrap();
    assert!(out.status.success(), "binary failed");
    let json = std::fs::read_to_string(&json_path).unwrap();
    assert!(
        json.contains("\"intra\": 1, \"inter\": 2"),
        "json pkg edges\n{json}"
    );
    assert!(
        json.contains("\"package_cycles\": [[\"packages/a\",\"packages/b\"]]"),
        "json pkg cycle\n{json}"
    );
    assert!(
        json.contains("\"dependency_crosscheck\""),
        "json crosscheck\n{json}"
    );
    assert!(
        json.contains("\"name\": \"left-pad\""),
        "json missing dep\n{json}"
    );
    assert!(
        json.contains("\"name\": \"moment\""),
        "json unused dep\n{json}"
    );

    let html_path = dir.join("out.html");
    let out = Command::new(bin)
        .arg(&dir)
        .args(["--no-open", "-o"])
        .arg(&html_path)
        .output()
        .unwrap();
    assert!(out.status.success());
    let html = std::fs::read_to_string(&html_path).unwrap();
    assert!(html.contains("Package coupling"), "html package coupling");
    assert!(
        html.contains("package dependency cycle(s) found"),
        "html pkg cycle"
    );
    assert!(
        html.contains("Package dependency matrix"),
        "html pkg matrix"
    );
    assert!(
        html.contains("Declared vs imported"),
        "html crosscheck card"
    );
    assert!(html.contains("left-pad"), "html missing dep");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn diff_and_fail_on_and_markdown_are_reported() {
    let dir = fixture("diff");
    let baseline = PathBuf::from(".tmp-test-diff-baseline.json");
    let _ = std::fs::remove_file(&baseline);
    let bin = env!("CARGO_BIN_EXE_codebase-stats");
    let out = Command::new(bin)
        .arg(&dir)
        .args(["--format", "json", "--no-open", "-o"])
        .arg(&baseline)
        .output()
        .unwrap();
    assert!(out.status.success(), "baseline run failed");

    // Introduce an import cycle and an extra marker.
    std::fs::write(
        dir.join("src/graph_a.rs"),
        "use crate::graph_b::B;\npub fn a() {}\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("src/graph_b.rs"),
        "use crate::graph_a::A;\npub fn b() {}\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("app.py"),
        "# py comment\nprint('hi')  # TODO py\n# TODO extra\n",
    )
    .unwrap();

    let out = Command::new(bin)
        .arg(&dir)
        .args(["--format", "text", "--diff"])
        .arg(&baseline)
        .args(["--fail-on", "cycles>0"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "fail-on must exit 1");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("Diff vs baseline"), "text diff\n{text}");
    assert!(text.contains("File cycles"), "text diff cycles\n{text}");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("fail-on: cycles>0"),
        "stderr fail-on\n{stderr}"
    );

    // A rule that does not trigger exits 0 and JSON carries the diff.
    let json_path = dir.join("out.json");
    let out = Command::new(bin)
        .arg(&dir)
        .args(["--format", "json", "--no-open", "--diff"])
        .arg(&baseline)
        .args(["--fail-on", "markers>999999", "-o"])
        .arg(&json_path)
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "non-triggered fail-on must exit 0"
    );
    let json = std::fs::read_to_string(&json_path).unwrap();
    assert!(json.contains("\"diff\": {"), "json diff\n{json}");
    assert!(
        json.contains("\"file\": {\"baseline\": 0, \"current\": 1, \"delta\": 1}"),
        "json cycle delta\n{json}"
    );

    // Special rules require a baseline.
    let out = Command::new(bin)
        .arg(&dir)
        .args(["--fail-on", "markers_increased"])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(2),
        "special rule without baseline must exit 2"
    );

    let md_path = dir.join("out.md");
    let out = Command::new(bin)
        .arg(&dir)
        .args(["--format", "md", "--no-open", "--diff"])
        .arg(&baseline)
        .arg("-o")
        .arg(&md_path)
        .output()
        .unwrap();
    assert!(out.status.success(), "md run failed");
    let md = std::fs::read_to_string(&md_path).unwrap();
    assert!(md.contains("# Codebase stats"), "md title\n{md}");
    assert!(md.contains("## Languages"), "md languages\n{md}");
    assert!(md.contains("## Diff vs baseline"), "md diff\n{md}");

    let html_path = dir.join("out.html");
    let out = Command::new(bin)
        .arg(&dir)
        .args(["--no-open", "--diff"])
        .arg(&baseline)
        .arg("-o")
        .arg(&html_path)
        .output()
        .unwrap();
    assert!(out.status.success(), "html run failed");
    let html = std::fs::read_to_string(&html_path).unwrap();
    assert!(html.contains("Diff vs baseline"), "html diff card");
    assert!(
        html.contains("Code change by language"),
        "html diff languages card"
    );

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_file(&baseline);
}

#[test]
fn config_file_excludes_and_sets_defaults() {
    let dir = fixture("config");
    let baseline = PathBuf::from(".tmp-test-config-baseline.json");
    let _ = std::fs::remove_file(&baseline);
    let bin = env!("CARGO_BIN_EXE_codebase-stats");
    let out = Command::new(bin)
        .arg(&dir)
        .args(["--format", "json", "--no-open", "-o"])
        .arg(&baseline)
        .output()
        .unwrap();
    assert!(out.status.success(), "baseline run failed");

    std::fs::create_dir_all(dir.join("vendor")).unwrap();
    let big: String = (0..30)
        .map(|i| format!("pub fn vendor_fn_{i}() -> i32 {{ {i} }}\n"))
        .collect();
    std::fs::write(dir.join("vendor/big.rs"), big).unwrap();
    std::fs::write(
        dir.join(".codebase-stats.toml"),
        "exclude = [\"vendor\"]\nexclude_languages = [\"JSON\"]\nformat = \"text\"\n\n[diff]\nbaseline = \"../.tmp-test-config-baseline.json\"\n",
    )
    .unwrap();

    // No flags: discovery + config defaults (format text, exclude, baseline).
    let out = Command::new(bin).arg(&dir).output().unwrap();
    assert!(out.status.success(), "config run failed");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.contains("Diff vs baseline"),
        "config baseline diff\n{text}"
    );
    assert!(
        !text.contains("vendor/big.rs"),
        "vendor must be excluded\n{text}"
    );

    // Explicit missing config is an error.
    let out = Command::new(bin)
        .arg(&dir)
        .args(["--config", "no-such-config.toml"])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(2),
        "missing explicit config must exit 2"
    );

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_file(&baseline);
}
