//! Git history collection by shelling out to `git log --numstat`.
//! Parsing is a pure function of the log text so it is unit-testable
//! without a repository.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::process::Command;

#[derive(Debug, Default, Clone)]
pub struct GitFile {
    pub commits: u32,
    pub additions: u64,
    pub deletions: u64,
    pub last_ts: u64,
    /// Commits per author for this file.
    pub authors: HashMap<String, u32>,
}

impl GitFile {
    pub fn churn(&self) -> u64 {
        self.additions + self.deletions
    }
}

/// Activity aggregated by UTC calendar day of the commit timestamp.
#[derive(Debug, Default, Clone)]
pub struct DailyStat {
    pub date: String,
    pub commits: u32,
    pub additions: u64,
    pub deletions: u64,
    /// Distinct paths touched that day.
    pub files: u32,
    /// Distinct commit authors that day.
    pub authors: u32,
    /// Additions in the first commit (oldest first) touching each path
    /// within the parsed history window.
    pub new_file_additions: u64,
}

impl DailyStat {
    pub fn net(&self) -> i64 {
        self.additions as i64 - self.deletions as i64
    }
    pub fn churn(&self) -> u64 {
        self.additions + self.deletions
    }
}

type CommitRecord = (u64, String, Vec<(String, u64, u64)>);

#[derive(Debug, Default, Clone)]
pub struct GitReport {
    pub commits: u32,
    pub contributors: Vec<(String, u32)>,
    pub recent_30d: u32,
    pub recent_90d: u32,
    pub files: HashMap<String, GitFile>,
    pub daily: Vec<DailyStat>,
    pub blame: Vec<BlameMark>,
}

/// One marker line located by `git blame`: the commit that last
/// touched that line (author + timestamp).
#[derive(Debug, Clone)]
pub struct BlameMark {
    pub path: String,
    pub line: u32,
    pub marker: String,
    pub author: String,
    pub timestamp: u64,
}

const DAY: u64 = 86_400;

/// Parse `git log --numstat --format=%x1e%H%x1f%an%x1f%at` output.
/// Recent windows are measured back from the newest commit in the log
/// so results are deterministic for a given history.
pub fn parse_git_log(text: &str) -> GitReport {
    let mut report = GitReport::default();
    let mut authors: HashMap<String, u32> = HashMap::new();
    let mut stamps: Vec<u64> = Vec::new();
    let mut records: Vec<CommitRecord> = Vec::new();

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
        *authors.entry(author.clone()).or_default() += 1;
        stamps.push(ts);

        let mut touched: Vec<(String, u64, u64)> = Vec::new();
        for line in lines {
            if line.is_empty() {
                continue;
            }
            let mut parts = line.splitn(3, '\t');
            let (Some(adds), Some(dels), Some(path)) = (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            let adds: u64 = adds.parse().unwrap_or(0);
            let dels: u64 = dels.parse().unwrap_or(0);
            let path = normalize_path(path);
            let entry = report.files.entry(path.clone()).or_default();
            entry.commits += 1;
            entry.additions += adds;
            entry.deletions += dels;
            entry.last_ts = entry.last_ts.max(ts);
            *entry.authors.entry(author.clone()).or_default() += 1;
            touched.push((path, adds, dels));
        }
        records.push((ts, author, touched));
    }

    if let Some(&max_ts) = stamps.iter().max() {
        report.recent_30d = stamps.iter().filter(|&&t| max_ts <= t + 30 * DAY).count() as u32;
        report.recent_90d = stamps.iter().filter(|&&t| max_ts <= t + 90 * DAY).count() as u32;
    }
    let mut contributors: Vec<(String, u32)> = authors.into_iter().collect();
    contributors.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    report.contributors = contributors;

    // Daily aggregation. Records arrive newest-first (git log order);
    // iterate oldest-first so a path's first touch in the window is the
    // chronologically earliest commit touching it.
    let mut by_day: BTreeMap<String, DailyStat> = BTreeMap::new();
    let mut files_by_day: HashMap<String, HashSet<String>> = HashMap::new();
    let mut authors_by_day: HashMap<String, HashSet<String>> = HashMap::new();
    let mut seen_files: HashSet<String> = HashSet::new();
    for (ts, author, touched) in records.iter().rev() {
        let stamp = std::time::UNIX_EPOCH + std::time::Duration::from_secs(*ts);
        let date = crate::format::fmt_time(stamp)[..10].to_string();
        let day = by_day.entry(date.clone()).or_insert_with(|| DailyStat {
            date: date.clone(),
            ..Default::default()
        });
        day.commits += 1;
        authors_by_day
            .entry(date.clone())
            .or_default()
            .insert(author.clone());
        for (path, adds, dels) in touched {
            day.additions += adds;
            day.deletions += dels;
            if !seen_files.contains(path) {
                day.new_file_additions += adds;
            }
            files_by_day
                .entry(date.clone())
                .or_default()
                .insert(path.clone());
        }
        for (path, _, _) in touched {
            seen_files.insert(path.clone());
        }
    }
    for day in by_day.values_mut() {
        day.files = files_by_day
            .get(&day.date)
            .map(|s| s.len() as u32)
            .unwrap_or(0);
        day.authors = authors_by_day
            .get(&day.date)
            .map(|s| s.len() as u32)
            .unwrap_or(0);
    }
    report.daily = by_day.into_values().collect();
    report
}

/// Parse `git blame --line-porcelain` output for one file, keeping
/// only lines whose content carries a TODO/FIXME/HACK/XXX marker.
/// `path` is the display path stored on each mark.
pub fn parse_blame(text: &str, path: &str) -> Vec<BlameMark> {
    use crate::analysis::lines::contains_ascii_ci;
    use crate::collect::MARKERS;
    let mut out = Vec::new();
    let mut final_line: u32 = 0;
    let mut author = String::new();
    let mut timestamp: u64 = 0;
    for line in text.lines() {
        if let Some(content) = line.strip_prefix('\t') {
            for marker in MARKERS {
                if contains_ascii_ci(content, marker) {
                    out.push(BlameMark {
                        path: path.to_string(),
                        line: final_line,
                        marker: marker.to_string(),
                        author: author.clone(),
                        timestamp,
                    });
                    break;
                }
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("author-time ") {
            timestamp = rest.trim().parse().unwrap_or(0);
        } else if let Some(rest) = line.strip_prefix("author ") {
            author = rest.trim().to_string();
        } else {
            // Header: "<sha> <orig> <final> <nlines>".
            let fields: Vec<&str> = line.split_whitespace().collect();
            if fields.len() >= 4
                && fields[0].chars().all(|c| c.is_ascii_hexdigit())
                && fields[0].len() >= 7
            {
                final_line = fields[2].parse().unwrap_or(0);
                author = String::new();
                timestamp = 0;
            }
        }
    }
    out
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
pub fn collect(root: &Path, since: Option<&str>, blame_paths: &[String]) -> Option<GitReport> {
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
    let prefix: Option<String> = root_abs
        .strip_prefix(&top_abs)
        .ok()
        .filter(|rel| !rel.as_os_str().is_empty())
        .map(|rel| {
            rel.components()
                .map(|c| c.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/")
                + "/"
        });
    if let Some(prefix) = &prefix {
        let old_map = std::mem::take(&mut report.files);
        report.files = old_map
            .into_iter()
            .filter_map(|(k, v)| k.strip_prefix(prefix).map(|s| (s.to_string(), v)))
            .collect();
    }

    // Blame only the marker-carrying files the caller asked for (one
    // git invocation per such file).
    for rel in blame_paths {
        let repo_path = match &prefix {
            Some(p) => format!("{p}{rel}"),
            None => rel.clone(),
        };
        let bout = Command::new("git")
            .args([
                "-C",
                root_arg.as_ref(),
                "blame",
                "--line-porcelain",
                "--",
                &repo_path,
            ])
            .output();
        if let Ok(bout) = bout {
            if bout.status.success() {
                report
                    .blame
                    .extend(parse_blame(&String::from_utf8_lossy(&bout.stdout), rel));
            }
        }
    }
    report.blame.sort_by_key(|b| b.timestamp);
    Some(report)
}

#[derive(Debug, Clone)]
pub struct DirOwnership {
    pub dir: String,
    pub tracked_files: u32,
    pub commits: u32,
    pub authors: u32,
    pub top_author: String,
    pub top_share_pct: f64,
    /// Authors needed (largest first) to reach 50% of the dir's commits.
    pub bus_factor_50: u32,
}

/// Per-top-directory ownership from per-file author commit counts.
/// Bus factor is the smallest number of top authors covering at
/// least half of the directory's commits (1 = single point of risk).
pub fn ownership_by_dir(files: &[crate::collect::FileStat], git: &GitReport) -> Vec<DirOwnership> {
    use std::collections::HashMap;
    let mut by_dir: HashMap<String, HashMap<String, u32>> = HashMap::new();
    let mut tracked: HashMap<String, u32> = HashMap::new();
    for f in files {
        let Some(g) = git.files.get(&f.rel_path) else {
            continue;
        };
        if g.commits == 0 || g.authors.is_empty() {
            continue;
        }
        *tracked.entry(f.top_dir.clone()).or_default() += 1;
        let entry = by_dir.entry(f.top_dir.clone()).or_default();
        for (author, commits) in &g.authors {
            *entry.entry(author.clone()).or_default() += *commits;
        }
    }
    let mut out: Vec<DirOwnership> = Vec::new();
    for (dir, authors) in by_dir {
        let total: u32 = authors.values().sum();
        if total == 0 {
            continue;
        }
        let mut sorted: Vec<(&String, &u32)> = authors.iter().collect();
        sorted.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
        let (top_author, top_commits) = sorted[0];
        let mut cumulative = 0u32;
        let mut bus = 0u32;
        for (_, c) in &sorted {
            cumulative += **c;
            bus += 1;
            if cumulative * 2 >= total {
                break;
            }
        }
        out.push(DirOwnership {
            dir: dir.clone(),
            tracked_files: tracked.get(&dir).copied().unwrap_or(0),
            commits: total,
            authors: authors.len() as u32,
            top_author: top_author.clone(),
            top_share_pct: *top_commits as f64 / total as f64 * 100.0,
            bus_factor_50: bus,
        });
    }
    out.sort_by(|a, b| b.commits.cmp(&a.commits).then_with(|| a.dir.cmp(&b.dir)));
    out
}

#[derive(Debug, Clone)]
pub struct OldestMarker {
    pub path: String,
    pub line: u32,
    pub marker: String,
    pub author: String,
    pub timestamp: u64,
    pub date: String,
    pub age_days: u64,
}

/// Oldest blame-located markers first. Age is measured back from the
/// newest timestamp in the parsed history/blame data.
pub fn oldest_markers(git: &GitReport, n: usize) -> Vec<OldestMarker> {
    let reference = git
        .files
        .values()
        .map(|g| g.last_ts)
        .chain(git.blame.iter().map(|b| b.timestamp))
        .max()
        .unwrap_or(0);
    let mut sorted: Vec<&BlameMark> = git.blame.iter().collect();
    sorted.sort_by(|a, b| {
        a.timestamp
            .cmp(&b.timestamp)
            .then_with(|| a.path.cmp(&b.path))
            .then_with(|| a.line.cmp(&b.line))
    });
    sorted
        .into_iter()
        .take(n)
        .map(|b| {
            let stamp = std::time::UNIX_EPOCH + std::time::Duration::from_secs(b.timestamp);
            let full = crate::format::fmt_time(stamp);
            OldestMarker {
                path: b.path.clone(),
                line: b.line,
                marker: b.marker.clone(),
                author: b.author.clone(),
                timestamp: b.timestamp,
                date: if full.len() >= 10 {
                    full[..10].to_string()
                } else {
                    full
                },
                age_days: reference.saturating_sub(b.timestamp) / DAY,
            }
        })
        .collect()
}
