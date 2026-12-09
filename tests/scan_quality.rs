//! End-to-end quality signals (0.7.0): complexity/doc/public,
//! type-2 clones, test gaps, license headers, blame ages and
//! ownership — split from `scan_cli.rs` to keep both files in budget.

use std::path::PathBuf;
use std::process::Command;

fn fixture(name: &str) -> PathBuf {
    let dir = PathBuf::from(format!(".tmp-test-{name}-scan"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/main.rs"), "fn main() {}\n").unwrap();
    std::fs::write(dir.join("app.py"), "print('hi')\n").unwrap();
    std::fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"fixture\"\nversion = \"0.1.0\"\n\n[dependencies]\nserde = \"1\"\n",
    )
    .unwrap();
    dir
}

#[test]
fn quality_signals_are_reported_in_all_formats() {
    let git_ok = Command::new("git")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !git_ok {
        return;
    }
    let dir = fixture("quality");
    std::fs::write(
        dir.join("src/complex.rs"),
        concat!(
            "// Copyright 2024 Example\n",
            "// TODO old task\n",
            "/// Branchy documented pub function.\n",
            "pub fn branchy(x: i32) -> i32 {\n",
            "    if x == 0 { return 0; }\n",
            "    if x == 1 { return 1; }\n",
            "    if x == 2 { return 2; }\n",
            "    if x == 3 { return 3; }\n",
            "    if x == 4 { return 4; }\n",
            "    if x == 5 { return 5; }\n",
            "    if x == 6 { return 6; }\n",
            "    if x == 7 { return 7; }\n",
            "    if x == 8 { return 8; }\n",
            "    if x == 9 { return 9; }\n",
            "    if x == 10 { return 10; }\n",
            "    x\n",
            "}\n",
        ),
    )
    .unwrap();
    std::fs::write(
        dir.join("src/renamed_a.rs"),
        "let alpha = compute(first_value);\nlet beta = process(alpha, 10);\nlet gamma = finish(beta);\nlet delta = report(gamma);\nlet epsilon = total(delta);\nlet zeta = done(epsilon);\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("src/renamed_b.rs"),
        "let one = calculate(second_value);\nlet two = handle(one, 99);\nlet three = complete(two);\nlet four = emit(three);\nlet five = aggregate(four);\nlet six = conclude(five);\n",
    )
    .unwrap();
    std::fs::write(dir.join("src/orphan.rs"), "pub fn orphan() -> i32 { 42 }\n").unwrap();
    std::fs::write(dir.join("src/foo.rs"), "pub fn foo() -> i32 { 1 }\n").unwrap();
    std::fs::write(
        dir.join("src/foo_test.rs"),
        "#[test]\nfn foo_works() { assert_eq!(super::foo(), 1); }\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("src/empty_test.rs"),
        "#[test]\nfn does_nothing() {}\n",
    )
    .unwrap();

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
    std::fs::write(dir.join("src/orphan.rs"), "pub fn orphan() -> i32 { 43 }\n").unwrap();
    run_git(&["add", "."], None);
    run_git(
        &["commit", "-q", "-m", "two"],
        Some("2024-01-03T10:00:00+00:00"),
    );

    let bin = env!("CARGO_BIN_EXE_codebase-stats");
    let out = Command::new(bin)
        .arg(&dir)
        .args(["--format", "text"])
        .output()
        .unwrap();
    assert!(out.status.success(), "binary failed");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("complexity 12"), "text complexity\n{text}");
    assert!(text.contains("branchy"), "text branchy\n{text}");
    assert!(text.contains("src/orphan.rs"), "text test gap\n{text}");
    assert!(
        text.contains("src/empty_test.rs"),
        "text assert gap\n{text}"
    );
    assert!(text.contains("renamed_b.rs"), "text type2 clone\n{text}");
    assert!(
        text.contains("Oldest markers (git blame)"),
        "text blame\n{text}"
    );
    assert!(
        text.contains("Ownership by directory"),
        "text ownership\n{text}"
    );
    assert!(
        text.contains("License headers: 1 of"),
        "text license\n{text}"
    );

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
        json.contains("\"most_complex\""),
        "json most_complex\n{json}"
    );
    assert!(
        json.contains("\"name\": \"branchy\""),
        "json branchy\n{json}"
    );
    assert!(
        json.contains("\"complexity\": 12"),
        "json complexity 12\n{json}"
    );
    assert!(json.contains("\"test_gaps\""), "json test_gaps\n{json}");
    assert!(
        json.contains("\"clones_type2\""),
        "json clones_type2\n{json}"
    );
    assert!(json.contains("renamed_b.rs"), "json type2 pair\n{json}");
    assert!(json.contains("\"oldest_markers\""), "json oldest\n{json}");
    assert!(json.contains("\"ownership\""), "json ownership\n{json}");
    assert!(
        json.contains("\"license_files\": 1"),
        "json license\n{json}"
    );
    assert!(json.contains("\"public_total\""), "json public\n{json}");

    let md_path = dir.join("out.md");
    let out = Command::new(bin)
        .arg(&dir)
        .args(["--format", "md", "--no-open", "-o"])
        .arg(&md_path)
        .output()
        .unwrap();
    assert!(out.status.success(), "md run failed");
    let md = std::fs::read_to_string(&md_path).unwrap();
    assert!(md.contains("Most complex"), "md complex\n{md}");
    assert!(md.contains("type-2"), "md type2\n{md}");
    assert!(md.contains("Oldest marker"), "md blame\n{md}");

    let html_path = dir.join("out.html");
    let out = Command::new(bin)
        .arg(&dir)
        .args(["--no-open", "-o"])
        .arg(&html_path)
        .output()
        .unwrap();
    assert!(out.status.success(), "html run failed");
    let html = std::fs::read_to_string(&html_path).unwrap();
    assert!(html.contains("Most complex functions"), "html complex card");
    assert!(
        html.contains("Test gaps (static heuristic)"),
        "html test gaps card"
    );
    assert!(html.contains("License headers"), "html license card");
    assert!(html.contains("renamed identifiers"), "html type2 card");
    assert!(
        html.contains("Oldest TODO/FIXME markers (git blame)"),
        "html blame card"
    );
    assert!(
        html.contains("Ownership & bus factor"),
        "html ownership card"
    );

    let _ = std::fs::remove_dir_all(&dir);
}
