//! End-to-end: scanning several local repos/folders in one run and
//! GitHub-style sources cloned from a local bare repository (no
//! network in CI: the clone source is a bare repo on disk).

use std::path::{Path, PathBuf};
use std::process::Command;

fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_codebase-stats"))
        .args(args)
        .output()
        .unwrap()
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Absolute path without the Windows extended-length prefix
/// (git cannot clone from such a path).
fn plain_abs(p: &Path) -> String {
    std::fs::canonicalize(p)
        .unwrap()
        .to_string_lossy()
        .replace("\\\\?\\", "")
}

#[test]
fn multi_local_github_clone_and_failures() {
    let base = PathBuf::from(".tmp-test-multi-scan");
    let _ = std::fs::remove_dir_all(&base);
    let out_base = PathBuf::from(".tmp-test-multi-out");
    let _ = std::fs::remove_dir_all(&out_base);
    std::fs::create_dir_all(&out_base).unwrap();

    let alpha = base.join("alpha");
    std::fs::create_dir_all(alpha.join("src")).unwrap();
    std::fs::write(alpha.join("src/main.rs"), "fn main() {}\n// TODO: alpha\n").unwrap();
    std::fs::write(alpha.join("app.py"), "print('hi')\n").unwrap();

    let beta = base.join("beta");
    std::fs::create_dir_all(beta.join("src")).unwrap();
    std::fs::write(
        beta.join("src/index.js"),
        "// FIXME: beta\nconsole.log(1);\n",
    )
    .unwrap();
    std::fs::write(beta.join("main.go"), "package main\n").unwrap();

    // A bare repo on disk stands in for a GitHub remote: cloneable by
    // git, no network involved.
    let srcwork = base.join("srcwork");
    std::fs::create_dir_all(srcwork.join("src")).unwrap();
    std::fs::write(
        srcwork.join("src/lib.rs"),
        "pub fn bare() {}\n// TODO: bare\n",
    )
    .unwrap();
    git(&srcwork, &["init", "-q"]);
    git(&srcwork, &["config", "user.email", "t@example.com"]);
    git(&srcwork, &["config", "user.name", "Tester"]);
    git(&srcwork, &["add", "."]);
    git(&srcwork, &["commit", "-q", "-m", "init"]);
    let bare = base.join("bare.git");
    let clone_out = Command::new("git")
        .args(["clone", "--bare", "-q"])
        .arg(&srcwork)
        .arg(&bare)
        .output()
        .unwrap();
    assert!(
        clone_out.status.success(),
        "bare clone failed: {}",
        String::from_utf8_lossy(&clone_out.stderr)
    );
    let bare_arg = plain_abs(&bare);

    // An existing directory that is not a repo: clone fails fast/offline.
    let not_repo = base.join("empty.git");
    std::fs::create_dir_all(&not_repo).unwrap();
    let not_repo_arg = plain_abs(&not_repo);

    let alpha_s = alpha.to_str().unwrap();
    let beta_s = beta.to_str().unwrap();

    // --- JSON multi ---
    let json_out = out_base.join("multi.json");
    assert!(run(&[
        alpha_s,
        beta_s,
        "--format",
        "json",
        "-o",
        json_out.to_str().unwrap()
    ])
    .status
    .success());
    let json = std::fs::read_to_string(&json_out).unwrap();
    assert!(
        json.contains("\"repo_count\": 2"),
        "json repo_count: {json}"
    );
    assert!(
        json.contains("\"label\": \"alpha\""),
        "json alpha missing: {json}"
    );
    assert!(
        json.contains("\"label\": \"beta\""),
        "json beta missing: {json}"
    );
    assert!(
        json.contains("\"totals\": {\"files\": 4"),
        "json totals: {json}"
    );
    assert!(json.contains("\"stats\": {"), "json embedded stats: {json}");

    // --- Text multi (stdout) ---
    let text_out = run(&[alpha_s, beta_s, "--format", "text"]);
    assert!(text_out.status.success());
    let text = String::from_utf8(text_out.stdout).unwrap();
    assert!(text.contains("Combined:"), "text combined missing: {text}");
    assert!(text.contains("=== alpha"), "text alpha section: {text}");
    assert!(text.contains("=== beta"), "text beta section: {text}");

    // --- HTML multi ---
    let html_out = out_base.join("multi.html");
    assert!(run(&[
        "--no-open",
        "-o",
        html_out.to_str().unwrap(),
        alpha_s,
        beta_s
    ])
    .status
    .success());
    let html = std::fs::read_to_string(&html_out).unwrap();
    assert!(
        html.contains("id=\"tab-all-overview\""),
        "html combined tab missing"
    );
    assert!(
        html.contains("id=\"tab-r0-overview\""),
        "html repo0 tab missing"
    );
    assert!(
        html.contains("id=\"tab-r1-overview\""),
        "html repo1 tab missing"
    );
    assert!(
        html.contains("All repositories"),
        "html combined heading missing"
    );
    assert!(
        html.contains("alpha/src/main.rs"),
        "html treemap prefixed path missing"
    );

    // --- CSV multi ---
    let csv_out = out_base.join("multi.csv");
    assert!(run(&[
        alpha_s,
        beta_s,
        "--format",
        "csv",
        "-o",
        csv_out.to_str().unwrap()
    ])
    .status
    .success());
    let csv = std::fs::read_to_string(&csv_out).unwrap();
    assert!(csv.starts_with("repo,path,language,"), "csv header: {csv}");
    assert!(csv.contains("alpha,src/main.rs"), "csv alpha row: {csv}");
    assert!(csv.contains("beta,src/index.js"), "csv beta row: {csv}");

    // --- SARIF multi (URIs prefixed with the repo label) ---
    let sarif_out = out_base.join("multi.sarif");
    assert!(run(&[
        alpha_s,
        beta_s,
        "--format",
        "sarif",
        "-o",
        sarif_out.to_str().unwrap()
    ])
    .status
    .success());
    let sarif = std::fs::read_to_string(&sarif_out).unwrap();
    assert!(
        sarif.contains("\"uri\": \"alpha/src/main.rs\""),
        "sarif prefixed uri: {sarif}"
    );
    assert!(
        sarif.contains("\"uri\": \"beta/src/index.js\""),
        "sarif beta uri: {sarif}"
    );

    // --- GitHub-style clone from the bare repo + local repo ---
    let clone_dest = PathBuf::from(".tmp/codebase-stats-clones/bare");
    let _ = std::fs::remove_dir_all(&clone_dest);
    let out = run(&["--github", &bare_arg, alpha_s, "--format", "text"]);
    assert!(out.status.success(), "clone run failed");
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("=== bare"), "clone label section: {text}");
    assert!(
        text.contains("=== alpha"),
        "clone run alpha section: {text}"
    );
    assert!(
        !clone_dest.exists(),
        "clone should be cleaned up by default"
    );

    // --keep-clones keeps the clone (single-source run).
    let out = run(&["--github", &bare_arg, "--keep-clones", "--format", "text"]);
    assert!(out.status.success());
    assert!(clone_dest.exists(), "--keep-clones should keep the clone");
    let _ = std::fs::remove_dir_all(&clone_dest);

    // --- Partial failure: one bad source, report still written ---
    let partial_out = out_base.join("partial.json");
    assert!(run(&[
        "--github",
        &not_repo_arg,
        alpha_s,
        "--format",
        "json",
        "-o",
        partial_out.to_str().unwrap()
    ])
    .status
    .success());
    let json = std::fs::read_to_string(&partial_out).unwrap();
    assert!(
        json.contains("\"label\": \"alpha\""),
        "partial alpha: {json}"
    );
    assert!(
        json.contains("\"label\": \"empty\""),
        "partial failure label: {json}"
    );
    assert!(json.contains("git clone"), "partial failure error: {json}");

    // --- All sources fail: non-zero exit ---
    let out = run(&["--github", &not_repo_arg, "--format", "text"]);
    assert!(!out.status.success(), "all-fail should exit non-zero");

    // --- --diff is rejected in multi mode ---
    let out = run(&[alpha_s, beta_s, "--diff", "base.json", "--format", "text"]);
    assert_eq!(out.status.code(), Some(2), "diff+multi exit code");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("not supported"),
        "diff+multi message: {stderr}"
    );

    // --- --fail-on evaluates per repo ---
    let out = run(&[alpha_s, beta_s, "--format", "text", "--fail-on", "files>0"]);
    assert_eq!(out.status.code(), Some(1), "fail-on multi exit code");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("[alpha]"), "fail-on label: {stderr}");

    let _ = std::fs::remove_dir_all(&base);
    let _ = std::fs::remove_dir_all(&out_base);
    let _ = std::fs::remove_dir_all(&clone_dest);
}
