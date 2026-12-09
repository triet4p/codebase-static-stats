//! GitHub sources: parse a repo spec, list a user's repositories and
//! clone them shallowly with the `git` CLI.
//!
//! Listing uses the GitHub API through the `gh` CLI when present and
//! falls back to `curl`; cloning always goes through `git clone`, so
//! no HTTP/TLS dependency is added. Both subprocesses already exist
//! on any machine that can use this tool's git features.

use std::path::{Path, PathBuf};
use std::process::Command;

/// A repository to clone: display label plus the URL/path given to git.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoSpec {
    pub label: String,
    pub clone_url: String,
}

/// One repository returned by the listing API.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedRepo {
    pub full_name: String,
    pub clone_url: String,
    pub is_fork: bool,
    pub is_archived: bool,
}

fn valid_segment(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
}

/// Parse `--github <spec>`: `owner/repo`, an https/ssh URL, a `git@`
/// SSH spec, or any other git URL/path passed through unchanged
/// (e.g. a local bare repository used in tests).
pub fn parse_spec(arg: &str) -> Result<RepoSpec, String> {
    let spec = arg.trim();
    if spec.is_empty() {
        return Err("empty --github spec".to_string());
    }
    // SSH form: git@github.com:owner/repo(.git)
    if let Some(rest) = spec.strip_prefix("git@") {
        if let Some((_host, path)) = rest.split_once(':') {
            let label = path.trim_end_matches('/').trim_end_matches(".git");
            let parts: Vec<&str> = label.split('/').collect();
            if parts.len() == 2 && parts.iter().all(|p| valid_segment(p)) {
                return Ok(RepoSpec {
                    label: label.to_string(),
                    clone_url: spec.to_string(),
                });
            }
        }
        return Err(format!("invalid --github spec: {arg}"));
    }
    // URL form: scheme://...
    if let Some((_scheme, rest)) = spec.split_once("://") {
        let trimmed = rest.trim_end_matches('/');
        let label = trimmed
            .trim_end_matches(".git")
            .rsplit('/')
            .next()
            .unwrap_or(trimmed)
            .to_string();
        if label.is_empty() {
            return Err(format!("invalid --github spec: {arg}"));
        }
        // Owner/repo label when the URL looks like a GitHub web URL.
        let segs: Vec<&str> = trimmed.trim_end_matches(".git").split('/').collect();
        let label = if segs.len() >= 3 && segs[0] == "github.com" {
            format!("{}/{}", segs[segs.len() - 2], segs[segs.len() - 1])
        } else {
            label
        };
        return Ok(RepoSpec {
            label,
            clone_url: spec.to_string(),
        });
    }
    // Existing local path (bare repo, directory): clone from it directly.
    if Path::new(spec).exists() {
        let label = Path::new(spec)
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| spec.to_string());
        let label = label.trim_end_matches(".git").to_string();
        return Ok(RepoSpec {
            label,
            clone_url: spec.to_string(),
        });
    }
    // Shorthand owner/repo.
    let parts: Vec<&str> = spec.split('/').collect();
    if parts.len() == 2
        && parts[0] != "."
        && parts[0] != ".."
        && parts.iter().all(|p| valid_segment(p))
    {
        let repo = parts[1].trim_end_matches(".git");
        if !valid_segment(repo) {
            return Err(format!("invalid --github spec: {arg}"));
        }
        return Ok(RepoSpec {
            label: format!("{}/{repo}", parts[0]),
            clone_url: format!("https://github.com/{}/{repo}.git", parts[0]),
        });
    }
    Err(format!(
        "invalid --github spec: {arg} (expected owner/repo, a git URL, or git@host:owner/repo)"
    ))
}

/// Validate a GitHub username for `--github-user`.
pub fn valid_username(user: &str) -> bool {
    !user.is_empty()
        && user.len() <= 39
        && user.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        && !user.starts_with('-')
        && !user.ends_with('-')
}

/// Directory name for a clone of `label` (filesystem-safe, unique-ish).
pub fn clone_dir_name(label: &str) -> String {
    let mut out = String::with_capacity(label.len());
    for c in label.chars() {
        match c {
            '/' => out.push_str("__"),
            '\\' | ':' => out.push('_'),
            other => out.push(other),
        }
    }
    out
}

/// Shallow-clone `spec.clone_url` into `dest` (recreated fresh).
/// Lifecycle (create/remove) is the caller's; see `remove_clone`.
pub fn clone_repo(spec: &RepoSpec, dest: &Path) -> Result<(), String> {
    if dest.exists() {
        std::fs::remove_dir_all(dest)
            .map_err(|e| format!("cannot clear {}: {e}", dest.display()))?;
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    let out = Command::new("git")
        .args(["clone", "--depth", "1", "--single-branch", "--quiet"])
        .arg(&spec.clone_url)
        .arg(dest)
        .output()
        .map_err(|e| format!("cannot run git clone (is git installed?): {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let tail: Vec<&str> = stderr.lines().rev().take(3).collect();
        let mut tail: Vec<&str> = tail.into_iter().rev().collect();
        tail.reverse();
        return Err(format!(
            "git clone {} failed: {}",
            spec.clone_url,
            tail.join(" | ")
        ));
    }
    Ok(())
}

/// Remove a clone directory created by `clone_repo`.
pub fn remove_clone(dest: &Path) {
    let _ = std::fs::remove_dir_all(dest);
}

fn run_capture(program: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| format!("cannot run {program}: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "{program} failed: {}",
            stderr.lines().last().unwrap_or("non-zero exit")
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// List all repositories of a GitHub user via the GitHub API.
/// Tries `gh repo list` first (handles auth + limits), then falls
/// back to unauthenticated/paginated `curl` against api.github.com.
pub fn list_user_repos(user: &str) -> Result<Vec<ListedRepo>, String> {
    if !valid_username(user) {
        return Err(format!("invalid GitHub username: {user}"));
    }
    let mut errors: Vec<String> = Vec::new();
    match run_capture(
        "gh",
        &[
            "repo",
            "list",
            user,
            "--limit",
            "1000",
            "--json",
            "nameWithOwner,url,sshUrl,isFork,isArchived",
        ],
    ) {
        Ok(text) => return Ok(parse_listed_json(&text)),
        Err(e) => errors.push(e),
    }
    match list_via_curl(user) {
        Ok(repos) => Ok(repos),
        Err(e) => {
            errors.push(e);
            Err(format!(
                "cannot list repositories for {user} (install gh or curl, or check the username/network): {}",
                errors.join("; ")
            ))
        }
    }
}

fn list_via_curl(user: &str) -> Result<Vec<ListedRepo>, String> {
    let mut all = Vec::new();
    let mut page = 1u32;
    loop {
        let url = format!("https://api.github.com/users/{user}/repos?per_page=100&page={page}");
        let mut args: Vec<&str> = vec!["-fsSL", "-H", "Accept: application/vnd.github+json"];
        let token = std::env::var("GITHUB_TOKEN").unwrap_or_default();
        let auth;
        if !token.is_empty() {
            auth = format!("Authorization: Bearer {token}");
            args.push(auth.as_str());
        }
        args.push(&url);
        let text = run_capture("curl", &args)?;
        let batch = parse_listed_json(&text);
        if batch.is_empty() {
            break;
        }
        let n = batch.len();
        all.extend(batch);
        if n < 100 {
            break;
        }
        page += 1;
    }
    Ok(all)
}

/// Split a JSON array text into top-level object substrings using
/// brace-depth tracking (string-aware). Non-object content yields
/// no entries; incomplete trailing objects are dropped.
pub fn json_objects(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut in_str = false;
    let mut esc = false;
    let mut start: Option<usize> = None;
    for (i, &b) in bytes.iter().enumerate() {
        if in_str {
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == b'"' {
                in_str = false;
            }
            continue;
        }
        match b {
            b'"' => {
                in_str = true;
                if depth == 0 {
                    start = None;
                }
            }
            b'{' => {
                if depth == 0 {
                    start = Some(i);
                }
                depth += 1;
            }
            b'}' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    if let Some(s) = start.take() {
                        out.push(text[s..=i].to_string());
                    }
                }
            }
            _ => {}
        }
    }
    out
}

fn json_string_field(obj: &str, keys: &[&str]) -> Option<String> {
    for key in keys {
        let pat = format!("\"{key}\"");
        let Some(pos) = obj.find(&pat) else { continue };
        let rest = obj[pos + pat.len()..].trim_start();
        let Some(rest) = rest.strip_prefix(':') else {
            continue;
        };
        let rest = rest.trim_start();
        if !rest.starts_with('"') {
            continue;
        }
        // Parse a JSON string with the escapes GitHub/gh emit.
        let mut s = String::new();
        let mut chars = rest[1..].chars();
        while let Some(c) = chars.next() {
            match c {
                '"' => return Some(s),
                '\\' => match chars.next() {
                    Some('"') => s.push('"'),
                    Some('\\') => s.push('\\'),
                    Some('/') => s.push('/'),
                    Some('n') => s.push('\n'),
                    Some('t') => s.push('\t'),
                    Some('r') => s.push('\r'),
                    Some(other) => {
                        s.push('\\');
                        s.push(other);
                    }
                    None => break,
                },
                other => s.push(other),
            }
        }
        return None;
    }
    None
}

fn json_bool_field(obj: &str, keys: &[&str]) -> bool {
    for key in keys {
        let pat = format!("\"{key}\"");
        let Some(pos) = obj.find(&pat) else { continue };
        let rest = obj[pos + pat.len()..].trim_start();
        let Some(rest) = rest.strip_prefix(':') else {
            continue;
        };
        let rest = rest.trim_start();
        if rest.starts_with("true") {
            return true;
        }
        if rest.starts_with("false") {
            return false;
        }
    }
    false
}

/// Parse `gh repo list --json` output or a GitHub API page
/// (`/users/{u}/repos`) into `ListedRepo`s, in response order.
pub fn parse_listed_json(text: &str) -> Vec<ListedRepo> {
    let mut out = Vec::new();
    for obj in json_objects(text) {
        let Some(full_name) = json_string_field(&obj, &["nameWithOwner", "full_name"]) else {
            continue;
        };
        let clone_url = json_string_field(&obj, &["clone_url", "sshUrl", "url"])
            .unwrap_or_else(|| format!("https://github.com/{full_name}.git"));
        out.push(ListedRepo {
            full_name,
            clone_url,
            is_fork: json_bool_field(&obj, &["isFork", "fork"]),
            is_archived: json_bool_field(&obj, &["isArchived", "archived"]),
        });
    }
    out
}

/// Default clone scratch directory under the current directory.
pub fn default_clone_dir() -> PathBuf {
    std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join(".tmp")
        .join("codebase-stats-clones")
}
