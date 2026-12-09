use codebase_stats::cli::Format;
use codebase_stats::config::{load, parse_config};
use std::path::Path;

#[test]
fn parses_full_config_subset() {
    let text = r##"
# a comment
exclude = ["vendor", "generated/**"]
exclude_languages = [
  "JSON",
  "Markdown",
]
top = 5
format = "text"
max_file_size = "2MB"
hidden = true
fail_on = ["cycles>0", "markers>100"]

[diff]
baseline = "base.json"

[git]
no_git = false
git_since = "2024-01-01"
"##;
    let cfg = parse_config(text, None).unwrap();
    assert_eq!(cfg.exclude_paths, ["vendor", "generated/**"]);
    assert_eq!(cfg.exclude_languages, ["JSON", "Markdown"]);
    assert_eq!(cfg.top, Some(5));
    assert_eq!(cfg.format, Some(Format::Text));
    assert_eq!(cfg.max_file_size, Some(2 * 1024 * 1024));
    assert!(cfg.hidden);
    assert!(!cfg.no_git);
    assert_eq!(cfg.fail_on, ["cycles>0", "markers>100"]);
    assert_eq!(cfg.baseline.as_deref(), Some("base.json"));
    assert_eq!(cfg.git_since.as_deref(), Some("2024-01-01"));
}

#[test]
fn config_defaults_when_empty() {
    let cfg = parse_config("\n# only a comment\n", None).unwrap();
    assert!(cfg.exclude_paths.is_empty() && cfg.fail_on.is_empty());
    assert_eq!(cfg.format, None);
    assert!(!cfg.hidden && !cfg.no_git);
}

#[test]
fn config_rejects_bad_values() {
    assert!(parse_config("wat = true\n", None).is_err());
    assert!(parse_config("top = 5\ntop = 6\n", None).is_err());
    assert!(parse_config("hidden = yes\n", None).is_err());
    assert!(parse_config("format = \"xml\"\n", None).is_err());
    assert!(parse_config("[nope]\ntop = 5\n", None).is_err());
    assert!(parse_config("exclude = vendor\n", None).is_err());
}

#[test]
fn explicit_missing_config_is_an_error() {
    let err = load(Some(Path::new("no-such-config-0.6.0.toml")), Path::new("."));
    assert!(err.is_err());
}

#[test]
fn discovers_new_config_name_and_legacy_fallback() {
    let dir = Path::new(".tmp-test-config-names");
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).unwrap();
    // Legacy name is honored when the new one is absent.
    std::fs::write(dir.join(".codebase-stats.toml"), "top = 7\n").unwrap();
    let cfg = load(None, dir).unwrap();
    assert_eq!(cfg.top, Some(7));
    // New name wins when both exist.
    std::fs::write(dir.join(".code-stats.toml"), "top = 9\n").unwrap();
    let cfg = load(None, dir).unwrap();
    assert_eq!(cfg.top, Some(9));
    let _ = std::fs::remove_dir_all(dir);
}
