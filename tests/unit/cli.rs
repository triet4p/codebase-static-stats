use codebase_stats::cli::{parse_args, parse_size, Format};
use std::path::PathBuf;

#[test]
fn parses_path_and_flags() {
    let args: Vec<String> = ["repo", "--format=json", "--no-open", "--top", "5"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let cli = parse_args(&args).unwrap().unwrap();
    assert_eq!(cli.root, PathBuf::from("repo"));
    assert_eq!(cli.format, Format::Json);
    assert!(cli.no_open);
    assert_eq!(cli.top_n, 5);
}

#[test]
fn parses_sizes() {
    assert_eq!(parse_size("1024").unwrap(), 1024);
    assert_eq!(parse_size("5MB").unwrap(), 5 * 1024 * 1024);
    assert_eq!(parse_size("500KB").unwrap(), 500 * 1024);
    assert!(parse_size("nope").is_err());
}

#[test]
fn rejects_unknown_format_and_options() {
    assert!(parse_args(&["--format".into(), "xml".into()]).is_err());
    assert!(parse_args(&["--wat".into()]).is_err());
}

#[test]
fn parses_git_flags() {
    let args: Vec<String> = ["repo", "--no-git", "--git-since=2024-01-01"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let cli = parse_args(&args).unwrap().unwrap();
    assert!(!cli.opts.use_git);
    assert_eq!(cli.opts.git_since.as_deref(), Some("2024-01-01"));
}

#[test]
fn parses_diff_fail_on_config_and_md() {
    let args: Vec<String> = [
        "repo",
        "--format",
        "md",
        "--diff=base.json",
        "--fail-on",
        "cycles>0",
        "--fail-on=markers_increased",
        "--exclude",
        "vendor",
        "--config",
        "cfg.toml",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let cli = parse_args(&args).unwrap().unwrap();
    assert_eq!(cli.format, Format::Markdown);
    assert!(cli.format_explicit);
    assert_eq!(cli.diff, Some(PathBuf::from("base.json")));
    assert_eq!(cli.config, Some(PathBuf::from("cfg.toml")));
    assert_eq!(cli.fail_on, ["cycles>0", "markers_increased"]);
    assert_eq!(cli.exclude_paths, ["vendor"]);
}

#[test]
fn parses_multiple_roots_and_github_flags() {
    let args: Vec<String> = [
        "repo-a",
        "repo-b",
        "--github",
        "owner/repo",
        "--github",
        "https://github.com/o2/r2.git",
        "--github-user",
        "someuser",
        "--skip-forks",
        "--github-limit",
        "3",
        "--clone-dir",
        "clones",
        "--keep-clones",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let cli = parse_args(&args).unwrap().unwrap();
    assert_eq!(cli.root, PathBuf::from("repo-a"));
    assert_eq!(
        cli.roots,
        [PathBuf::from("repo-a"), PathBuf::from("repo-b")]
    );
    assert_eq!(cli.github, ["owner/repo", "https://github.com/o2/r2.git"]);
    assert_eq!(cli.github_user.as_deref(), Some("someuser"));
    assert!(cli.skip_forks);
    assert!(!cli.skip_archived);
    assert_eq!(cli.github_limit, Some(3));
    assert_eq!(cli.clone_dir, Some(PathBuf::from("clones")));
    assert!(cli.keep_clones);
    assert!(!cli.list_repos);
}

#[test]
fn rejects_github_flags_without_user_and_defaults_root() {
    let bad: Vec<String> = ["--skip-forks"].iter().map(|s| s.to_string()).collect();
    assert!(parse_args(&bad).is_err());
    let bad: Vec<String> = ["--list-repos"].iter().map(|s| s.to_string()).collect();
    assert!(parse_args(&bad).is_err());
    let bad: Vec<String> = ["--github-limit", "2"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert!(parse_args(&bad).is_err());

    // No positional and no GitHub source: default root is ".".
    let cli = parse_args(&[]).unwrap().unwrap();
    assert_eq!(cli.roots, [PathBuf::from(".")]);
    // GitHub-only: no implicit "." root.
    let args: Vec<String> = ["--github", "o/r"].iter().map(|s| s.to_string()).collect();
    let cli = parse_args(&args).unwrap().unwrap();
    assert!(cli.roots.is_empty());
    assert_eq!(cli.github, ["o/r"]);
}
