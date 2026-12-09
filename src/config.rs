//! `.code-stats.toml` support: a small hand-parsed TOML subset
//! (no TOML dependency added for a handful of keys).
//!
//! Discovery: `--config <FILE>` wins; otherwise
//! `<scan-root>/.code-stats.toml` when it exists, falling back to the
//! legacy `<scan-root>/.codebase-stats.toml` name. CLI flags
//! override config values; boolean CLI flags only ever turn options
//! on, so a config `false` cannot unset a CLI flag.

use crate::cli::{parse_size, Format};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Clone)]
pub struct Config {
    /// Directory containing the config file (for resolving the
    /// relative baseline path).
    pub dir: Option<PathBuf>,
    pub exclude_paths: Vec<String>,
    pub exclude_languages: Vec<String>,
    pub format: Option<Format>,
    pub top: Option<usize>,
    pub max_file_size: Option<u64>,
    pub hidden: bool,
    pub no_gitignore: bool,
    pub no_open: bool,
    pub no_git: bool,
    pub git_since: Option<String>,
    pub fail_on: Vec<String>,
    pub baseline: Option<String>,
}

/// Load config: explicit path (must exist), else the scan root's
/// `.code-stats.toml` when present, else the legacy
/// `.codebase-stats.toml`, else defaults.
pub fn load(explicit: Option<&Path>, root: &Path) -> Result<Config, String> {
    let path = match explicit {
        Some(p) => Some(p.to_path_buf()),
        None => {
            let candidate = root.join(".code-stats.toml");
            let legacy = root.join(".codebase-stats.toml");
            if candidate.is_file() {
                Some(candidate)
            } else if legacy.is_file() {
                Some(legacy)
            } else {
                None
            }
        }
    };
    let Some(path) = path else {
        return Ok(Config::default());
    };
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("cannot read config {}: {e}", path.display()))?;
    let dir = path.parent().map(|p| p.to_path_buf());
    parse_config(&text, dir)
}

fn strip_comment(line: &str) -> &str {
    let mut in_single = false;
    let mut in_double = false;
    for (i, c) in line.char_indices() {
        match c {
            '\'' if !in_double => in_single = !in_single,
            '"' if !in_single => in_double = !in_double,
            '#' if !in_single && !in_double => return &line[..i],
            _ => {}
        }
    }
    line
}

fn parse_string_value(v: &str, line_no: usize) -> Result<String, String> {
    let v = v.trim();
    if v.len() >= 2 && v.starts_with('"') && v.ends_with('"') {
        let inner = &v[1..v.len() - 1];
        let mut out = String::with_capacity(inner.len());
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some(next @ ('"' | '\\')) => out.push(next),
                    Some(other) => {
                        out.push('\\');
                        out.push(other);
                    }
                    None => out.push('\\'),
                }
            } else {
                out.push(c);
            }
        }
        Ok(out)
    } else if v.len() >= 2 && v.starts_with('\'') && v.ends_with('\'') {
        Ok(v[1..v.len() - 1].to_string())
    } else {
        Err(format!("config line {line_no}: expected a quoted string"))
    }
}

fn parse_array(v: &str, line_no: usize) -> Result<Vec<String>, String> {
    let v = v.trim();
    if !v.starts_with('[') || !v.ends_with(']') {
        return Err(format!("config line {line_no}: expected an array"));
    }
    let inner = v[1..v.len() - 1].trim();
    if inner.is_empty() {
        return Ok(Vec::new());
    }
    let mut parts: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut in_single = false;
    let mut in_double = false;
    for c in inner.chars() {
        match c {
            '\'' if !in_double => {
                in_single = !in_single;
                cur.push(c);
            }
            '"' if !in_single => {
                in_double = !in_double;
                cur.push(c);
            }
            ',' if !in_single && !in_double => {
                parts.push(cur.trim().to_string());
                cur = String::new();
            }
            _ => cur.push(c),
        }
    }
    if in_single || in_double {
        return Err(format!(
            "config line {line_no}: unterminated string in array"
        ));
    }
    parts.push(cur.trim().to_string());
    let mut out = Vec::new();
    for part in parts {
        if part.is_empty() {
            continue;
        }
        out.push(parse_string_value(&part, line_no)?);
    }
    Ok(out)
}

fn parse_bool(v: &str, line_no: usize) -> Result<bool, String> {
    match v.trim() {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(format!("config line {line_no}: expected true or false")),
    }
}

pub fn parse_config(text: &str, dir: Option<PathBuf>) -> Result<Config, String> {
    let mut cfg = Config {
        dir,
        ..Default::default()
    };
    // Join multi-line arrays into logical lines first.
    let mut logical: Vec<String> = Vec::new();
    for raw in text.lines() {
        if let Some(last) = logical.last_mut() {
            let trimmed = last.trim_end();
            let opens = trimmed.matches('[').count();
            let closes = trimmed.matches(']').count();
            if opens > closes && !trimmed.starts_with('[') {
                last.push(' ');
                last.push_str(raw.trim());
                continue;
            }
        }
        logical.push(raw.to_string());
    }
    let mut seen_keys: HashSet<String> = HashSet::new();
    for (idx, raw) in logical.iter().enumerate() {
        let line_no = idx + 1;
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') {
            if !line.ends_with(']') {
                return Err(format!("config line {line_no}: malformed section header"));
            }
            let section = line[1..line.len() - 1].trim();
            if !matches!(section, "scan" | "report" | "diff" | "git") {
                return Err(format!(
                    "config line {line_no}: unknown section [{section}]"
                ));
            }
            continue;
        }
        let Some(eq) = line.find('=') else {
            return Err(format!("config line {line_no}: expected key = value"));
        };
        let key = line[..eq].trim();
        let value = line[eq + 1..].trim();
        if !seen_keys.insert(key.to_string()) {
            return Err(format!("config line {line_no}: duplicate key {key}"));
        }
        match key {
            "exclude" | "exclude_paths" => cfg.exclude_paths = parse_array(value, line_no)?,
            "exclude_languages" => cfg.exclude_languages = parse_array(value, line_no)?,
            "fail_on" => {
                cfg.fail_on = if value.starts_with('[') {
                    parse_array(value, line_no)?
                } else {
                    vec![parse_string_value(value, line_no)?]
                }
            }
            "format" => {
                let f = parse_string_value(value, line_no)?.to_ascii_lowercase();
                cfg.format = Some(match f.as_str() {
                    "html" => Format::Html,
                    "json" => Format::Json,
                    "text" | "txt" => Format::Text,
                    "md" | "markdown" => Format::Markdown,
                    other => return Err(format!("config line {line_no}: unknown format: {other}")),
                });
            }
            "top" => {
                let n: usize = value
                    .parse()
                    .map_err(|_| format!("config line {line_no}: top expects a number"))?;
                if n == 0 {
                    return Err(format!("config line {line_no}: top must be positive"));
                }
                cfg.top = Some(n);
            }
            "max_file_size" => {
                let raw = if value.starts_with('"') || value.starts_with('\'') {
                    parse_string_value(value, line_no)?
                } else {
                    value.to_string()
                };
                cfg.max_file_size =
                    Some(parse_size(&raw).map_err(|e| format!("config line {line_no}: {e}"))?);
            }
            "hidden" => cfg.hidden = parse_bool(value, line_no)?,
            "no_gitignore" => cfg.no_gitignore = parse_bool(value, line_no)?,
            "no_open" => cfg.no_open = parse_bool(value, line_no)?,
            "no_git" => cfg.no_git = parse_bool(value, line_no)?,
            "git_since" => cfg.git_since = Some(parse_string_value(value, line_no)?),
            "baseline" => cfg.baseline = Some(parse_string_value(value, line_no)?),
            other => {
                return Err(format!("config line {line_no}: unknown key {other}"));
            }
        }
    }
    Ok(cfg)
}
