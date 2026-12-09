//! Git history collection by shelling out to `git log --numstat`.
//! Parsing is a pure function of the log text so it is unit-testable
//! without a repository.

use std::collections::HashMap;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Default, Clone)]
pub struct GitFile {
    pub commits: u32,
    pub additions: u64,
    pub deletions: u64,
    pub last_ts: u64,
}

impl GitFile {
    pub fn churn(&self) -> u64 {
        self.additions + self.deletions
    }
}

#[derive(Debug, Default, Clone)]
pub struct GitReport {
    pub commits: u32,
    pub contributors: Vec<(String, u32)>,
    pub recent_30d: u32,
    pub recent_90d: u32,
    pub files: HashMap<String, GitFile>,
}

const DAY: u64 = 86_400;

/// Parse `git log --numstat --format=%x1e%H%x1f%an%x1f%at` output.
/// Recent windows are measured back from the newest commit in the log
/// so results are deterministic for a given history.
pub fn parse_git_log(text: &str) -> GitReport {
    let mut report = GitReport::default();
    let mut authors: HashMap<String, u32> = HashMap::new();
    let mut stamps: Vec<u64> = Vec::new();

    for record in text.split('\u{1e}') {
        let record = record.trim_start_matches('\n');
        if record.trim().is_empty() {
            continue;
        }
        let mut lines = record.lines();
        let Some(header) = lines.next() else {
            continue;
        };
        let fields: Vec<&str> = header.split('\u{1f}').collect();
        if fields.len() < 3 {
            continue;
        }
        let author = fields[1].trim().to_string();
        let ts: u64 = fields[2].trim().parse().unwrap_or(0);
        report.commits += 1;
        *authors.entry(author).or_default() += 1;
        stamps.push(ts);

        for line in lines {
            if line.is_empty() {
                continue;
            }
            let mut parts = line.splitn(3, '\t');
            let (Some(adds), Some(dels), Some(path)) = (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            let entry = report.files.entry(normalize_path(path)).or_default();
            entry.commits += 1;
            entry.additions += adds.parse::<u64>().unwrap_or(0);
            entry.deletions += dels.parse::<u64>().unwrap_or(0);
            entry.last_ts = entry.last_ts.max(ts);
        }
    }

    if let Some(&max_ts) = stamps.iter().max() {
        report.recent_30d = stamps.iter().filter(|&&t| max_ts <= t + 30 * DAY).count() as u32;
        report.recent_90d = stamps.iter().filter(|&&t| max_ts <= t + 90 * DAY).count() as u32;
    }
    let mut contributors: Vec<(String, u32)> = authors.into_iter().collect();
    contributors.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    report.contributors = contributors;
    report
}

fn normalize_path(p: &str) -> String {
    let p = p.trim();
    if let Some(pos) = p.find(" => ") {
        let after = &p[pos + 4..];
        if let Some(brace) = p.find('{') {
            if let Some(close) = after.find('}') {
                return format!("{}{}{}", &p[..brace], &after[..close], &after[close + 1..]);
            }
        }
        return after.trim_end_matches('}').to_string();
    }
    p.to_string()
}

/// Collect history for the repository containing `root`. Returns None
/// when `root` is not inside a git work tree or git fails. Paths are
/// remapped relative to `root` (git reports repo-root-relative paths).
pub fn collect(root: &Path, since: Option<&str>) -> Option<GitReport> {
    let root_arg = root.to_string_lossy();
    let top_out = Command::new("git")
        .args(["-C", root_arg.as_ref(), "rev-parse", "--show-toplevel"])
        .output()
        .ok()?;
    if !top_out.status.success() {
        return None;
    }
    let toplevel = String::from_utf8_lossy(&top_out.stdout).trim().to_string();

    let mut cmd = Command::new("git");
    cmd.args([
        "-C",
        root_arg.as_ref(),
        "log",
        "--numstat",
        "--format=%x1e%H%x1f%an%x1f%at",
    ]);
    if let Some(since) = since {
        cmd.arg(format!("--since={since}"));
    }
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let mut report = parse_git_log(&String::from_utf8_lossy(&out.stdout));

    // Keep only files under the scanned root, keyed relative to it.
    let root_abs = std::fs::canonicalize(root).ok()?;
    let top_abs = std::fs::canonicalize(&toplevel).ok()?;
    if let Ok(rel) = root_abs.strip_prefix(&top_abs) {
        if !rel.as_os_str().is_empty() {
            let prefix = rel
                .components()
                .map(|c| c.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/")
                + "/";
            let old_map = std::mem::take(&mut report.files);
            report.files = old_map
                .into_iter()
                .filter_map(|(k, v)| k.strip_prefix(&prefix).map(|s| (s.to_string(), v)))
                .collect();
        }
    }
    Some(report)
}
