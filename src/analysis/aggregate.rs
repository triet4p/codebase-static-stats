//! Aggregations over scanned files, shared by every report format.

use crate::collect::FileStat;
use std::collections::HashMap;

#[derive(Debug, Default, Clone)]
pub struct LangAgg {
    pub name: String,
    pub files: u32,
    pub lines: u32,
    pub code: u32,
    pub blank: u32,
    pub comment: u32,
    pub bytes: u64,
    pub markers: u32,
    pub test_files: u32,
    pub test_code: u32,
}

pub fn by_language(files: &[FileStat]) -> Vec<LangAgg> {
    let mut map: HashMap<&str, LangAgg> = HashMap::new();
    for f in files {
        let e = map.entry(&f.lang).or_insert_with(|| LangAgg {
            name: f.lang.clone(),
            ..Default::default()
        });
        e.files += 1;
        e.lines += f.lines;
        e.code += f.code;
        e.blank += f.blank;
        e.comment += f.comment;
        e.bytes += f.bytes;
        e.markers += f.marker_total();
        if f.is_test {
            e.test_files += 1;
            e.test_code += f.code;
        }
    }
    let mut v: Vec<_> = map.into_values().collect();
    v.sort_by_key(|a| (std::cmp::Reverse(a.code), std::cmp::Reverse(a.files)));
    v
}

#[derive(Debug, Default, Clone)]
pub struct DirAgg {
    pub name: String,
    pub files: u32,
    pub code: u32,
    pub bytes: u64,
}

pub fn by_top_dir(files: &[FileStat]) -> Vec<DirAgg> {
    let mut map: HashMap<&str, DirAgg> = HashMap::new();
    for f in files {
        let e = map.entry(&f.top_dir).or_insert_with(|| DirAgg {
            name: f.top_dir.clone(),
            ..Default::default()
        });
        e.files += 1;
        e.code += f.code;
        e.bytes += f.bytes;
    }
    let mut v: Vec<_> = map.into_values().collect();
    v.sort_by_key(|d| std::cmp::Reverse(d.code));
    v
}

pub fn by_extension(files: &[FileStat]) -> Vec<(String, u32, u32)> {
    let mut map: HashMap<&str, (u32, u32)> = HashMap::new();
    for f in files {
        let e = map.entry(&f.ext).or_default();
        e.0 += 1;
        e.1 += f.code;
    }
    let mut v: Vec<(String, u32, u32)> = map
        .into_iter()
        .map(|(k, (c, l))| (k.to_string(), c, l))
        .collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.2));
    v
}

/// Groups of byte-identical non-empty files with wasted bytes, largest first.
pub fn duplicates(files: &[FileStat]) -> Vec<(u64, Vec<String>, u64)> {
    let mut map: HashMap<(u64, u64), Vec<String>> = HashMap::new();
    for f in files {
        if f.bytes > 0 {
            map.entry((f.bytes, f.hash))
                .or_default()
                .push(f.rel_path.clone());
        }
    }
    let mut v: Vec<(u64, Vec<String>, u64)> = map
        .into_values()
        .filter(|g| g.len() >= 2)
        .map(|g| {
            let size = g
                .first()
                .and_then(|p| files.iter().find(|f| &f.rel_path == p))
                .map(|f| f.bytes)
                .unwrap_or(0);
            let wasted = size * (g.len() as u64 - 1);
            (size, g, wasted)
        })
        .collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.2));
    v
}

/// (label, count) buckets of file sizes in bytes.
pub fn size_buckets(files: &[FileStat]) -> Vec<(&'static str, u32)> {
    const LABELS: [&str; 5] = ["< 1 KB", "1–10 KB", "10–100 KB", "100 KB–1 MB", "> 1 MB"];
    let mut counts = [0u32; 5];
    for f in files {
        let i = if f.bytes < 1024 {
            0
        } else if f.bytes < 10 * 1024 {
            1
        } else if f.bytes < 100 * 1024 {
            2
        } else if f.bytes <= 1024 * 1024 {
            3
        } else {
            4
        };
        counts[i] += 1;
    }
    LABELS.into_iter().zip(counts).collect()
}

/// (label, count) buckets of file line counts.
pub fn line_buckets(files: &[FileStat]) -> Vec<(&'static str, u32)> {
    const LABELS: [&str; 5] = ["0 lines", "1–49", "50–199", "200–999", "≥ 1000"];
    let mut counts = [0u32; 5];
    for f in files {
        let i = match f.lines {
            0 => 0,
            1..=49 => 1,
            50..=199 => 2,
            200..=999 => 3,
            _ => 4,
        };
        counts[i] += 1;
    }
    LABELS.into_iter().zip(counts).collect()
}

pub fn totals(files: &[FileStat]) -> (u32, u32, u32, u32, u64) {
    // (lines, code, blank, comment, bytes)
    files.iter().fold((0, 0, 0, 0, 0u64), |a, f| {
        (
            a.0 + f.lines,
            a.1 + f.code,
            a.2 + f.blank,
            a.3 + f.comment,
            a.4 + f.bytes,
        )
    })
}

#[derive(Debug, Default, Clone)]
pub struct TestRatio {
    pub test_files: u32,
    pub prod_files: u32,
    pub test_code: u32,
    pub prod_code: u32,
}

pub fn test_ratio(files: &[FileStat]) -> TestRatio {
    let mut r = TestRatio::default();
    for f in files {
        if f.is_test {
            r.test_files += 1;
            r.test_code += f.code;
        } else {
            r.prod_files += 1;
            r.prod_code += f.code;
        }
    }
    r
}

impl TestRatio {
    /// Test code as a percentage of all code (0 when there is none).
    pub fn test_share_pct(&self) -> f64 {
        let total = self.test_code + self.prod_code;
        if total == 0 {
            0.0
        } else {
            self.test_code as f64 * 100.0 / total as f64
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct FunctionStats {
    pub total: u32,
    pub avg_len: f64,
    pub median_len: u32,
    pub max_len: u32,
    pub over_50: u32,
    pub over_100: u32,
}

pub fn function_stats(files: &[FileStat]) -> FunctionStats {
    let mut lens: Vec<u32> = files
        .iter()
        .flat_map(|f| f.functions.iter().map(|fn_| fn_.len_lines))
        .collect();
    lens.sort_unstable();
    let total = lens.len() as u32;
    if total == 0 {
        return FunctionStats::default();
    }
    let sum: u64 = lens.iter().map(|&x| x as u64).sum();
    FunctionStats {
        total,
        avg_len: sum as f64 / total as f64,
        median_len: lens[(total as usize) / 2],
        max_len: *lens.last().unwrap_or(&0),
        over_50: lens.iter().filter(|&&x| x > 50).count() as u32,
        over_100: lens.iter().filter(|&&x| x > 100).count() as u32,
    }
}

/// Longest detected functions: (file, name, start_line, len_lines).
pub fn longest_functions(files: &[FileStat], n: usize) -> Vec<(String, String, u32, u32)> {
    let mut all: Vec<(String, String, u32, u32)> = files
        .iter()
        .flat_map(|f| {
            f.functions.iter().map(move |fn_| {
                (
                    f.rel_path.clone(),
                    fn_.name.clone(),
                    fn_.start_line,
                    fn_.len_lines,
                )
            })
        })
        .collect();
    all.sort_by_key(|x| std::cmp::Reverse(x.3));
    all.truncate(n);
    all
}

#[derive(Debug, Default, Clone)]
pub struct EolStats {
    pub crlf_files: u32,
    pub lf_files: u32,
    pub mixed_files: u32,
    pub tab_files: u32,
    pub space_files: u32,
}

pub fn eol_stats(files: &[FileStat]) -> EolStats {
    let mut s = EolStats::default();
    for f in files {
        match (f.crlf_lines > 0, f.lf_lines > 0) {
            (true, true) => s.mixed_files += 1,
            (true, false) => s.crlf_files += 1,
            (false, true) => s.lf_files += 1,
            (false, false) => {}
        }
        if f.tab_lines > 0 {
            s.tab_files += 1;
        }
        if f.space_lines > 0 {
            s.space_files += 1;
        }
    }
    s
}

/// Dependencies grouped by ecosystem, largest group first.
pub fn dependencies_by_ecosystem(
    deps: &[crate::analysis::manifest::Dep],
) -> Vec<(String, Vec<crate::analysis::manifest::Dep>)> {
    let mut map: HashMap<&str, Vec<crate::analysis::manifest::Dep>> = HashMap::new();
    for d in deps {
        map.entry(&d.ecosystem).or_default().push(d.clone());
    }
    let mut v: Vec<(String, Vec<crate::analysis::manifest::Dep>)> =
        map.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    v.sort_by_key(|(_, deps)| std::cmp::Reverse(deps.len()));
    v
}

#[derive(Debug, Clone)]
pub struct Hotspot {
    pub path: String,
    pub churn: u64,
    pub additions: u64,
    pub deletions: u64,
    pub commits: u32,
    pub code: u32,
    pub last_ts: u64,
    /// churn * (code + 1): frequently changed AND large files rank first.
    pub score: u64,
}

pub fn git_hotspots(
    files: &[FileStat],
    git: &crate::analysis::git::GitReport,
    n: usize,
) -> Vec<Hotspot> {
    let mut v: Vec<Hotspot> = files
        .iter()
        .filter_map(|f| {
            let g = git.files.get(&f.rel_path)?;
            let churn = g.churn();
            if churn == 0 {
                return None;
            }
            Some(Hotspot {
                path: f.rel_path.clone(),
                churn,
                additions: g.additions,
                deletions: g.deletions,
                commits: g.commits,
                code: f.code,
                last_ts: g.last_ts,
                score: churn * (f.code as u64 + 1),
            })
        })
        .collect();
    v.sort_by_key(|h| std::cmp::Reverse(h.score));
    v.truncate(n);
    v
}
