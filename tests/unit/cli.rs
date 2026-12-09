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
