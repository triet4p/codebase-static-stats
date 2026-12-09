//! Aggregations over scanned files, shared by every report format.

use crate::collect::FileStat;
use std::collections::{HashMap, HashSet};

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
    pub documented: u32,
    pub public_total: u32,
    pub avg_complexity: f64,
    pub max_complexity: u32,
    pub complex_over_10: u32,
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
    let spans: Vec<_> = files.iter().flat_map(|f| f.functions.iter()).collect();
    let complexity_sum: u64 = spans.iter().map(|s| s.complexity as u64).sum();
    FunctionStats {
        total,
        avg_len: sum as f64 / total as f64,
        median_len: lens[(total as usize) / 2],
        max_len: *lens.last().unwrap_or(&0),
        over_50: lens.iter().filter(|&&x| x > 50).count() as u32,
        over_100: lens.iter().filter(|&&x| x > 100).count() as u32,
        documented: spans.iter().filter(|s| s.has_doc).count() as u32,
        public_total: spans.iter().filter(|s| s.is_public).count() as u32,
        avg_complexity: complexity_sum as f64 / total as f64,
        max_complexity: spans.iter().map(|s| s.complexity).max().unwrap_or(0),
        complex_over_10: spans.iter().filter(|s| s.complexity > 10).count() as u32,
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

/// Most complex detected functions:
/// (file, name, start_line, len_lines, complexity).
pub fn most_complex_functions(
    files: &[FileStat],
    n: usize,
) -> Vec<(String, String, u32, u32, u32)> {
    let mut all: Vec<(String, String, u32, u32, u32)> = files
        .iter()
        .flat_map(|f| {
            f.functions.iter().map(move |fn_| {
                (
                    f.rel_path.clone(),
                    fn_.name.clone(),
                    fn_.start_line,
                    fn_.len_lines,
                    fn_.complexity,
                )
            })
        })
        .collect();
    all.sort_by(|a, b| {
        b.4.cmp(&a.4)
            .then_with(|| b.3.cmp(&a.3))
            .then_with(|| a.0.cmp(&b.0))
    });
    all.truncate(n);
    all
}

/// Complexity histogram buckets (label, count).
pub fn complexity_buckets(files: &[FileStat]) -> Vec<(&'static str, u32)> {
    let mut counts = [0u32; 5];
    for f in files {
        for s in &f.functions {
            let i = match s.complexity {
                0..=1 => 0,
                2..=5 => 1,
                6..=10 => 2,
                11..=20 => 3,
                _ => 4,
            };
            counts[i] += 1;
        }
    }
    ["1", "2-5", "6-10", "11-20", ">20"]
        .into_iter()
        .zip(counts)
        .collect()
}

/// Files with the most detected public/exported functions.
pub fn top_public_files(files: &[FileStat], n: usize) -> Vec<(String, u32)> {
    let mut v: Vec<(String, u32)> = files
        .iter()
        .filter_map(|f| {
            let c = f.functions.iter().filter(|s| s.is_public).count() as u32;
            (c > 0).then(|| (f.rel_path.clone(), c))
        })
        .collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    v.truncate(n);
    v
}

#[derive(Debug, Default, Clone)]
pub struct LicenseStats {
    pub with_header: u32,
    pub total: u32,
}

/// Files whose first non-blank lines carry a license/copyright header.
pub fn license_stats(files: &[FileStat]) -> LicenseStats {
    LicenseStats {
        with_header: files.iter().filter(|f| f.has_license).count() as u32,
        total: files.len() as u32,
    }
}

/// Files detected as generated (header says so in the first lines).
pub fn generated_files(files: &[FileStat]) -> Vec<String> {
    let mut v: Vec<String> = files
        .iter()
        .filter(|f| f.is_generated)
        .map(|f| f.rel_path.clone())
        .collect();
    v.sort();
    v
}

/// Files detected as minified (long lines, high average length).
pub fn minified_files(files: &[FileStat]) -> Vec<String> {
    let mut v: Vec<String> = files
        .iter()
        .filter(|f| f.is_minified)
        .map(|f| f.rel_path.clone())
        .collect();
    v.sort();
    v
}

/// Files starting with a UTF-8 BOM.
pub fn bom_files(files: &[FileStat]) -> Vec<String> {
    let mut v: Vec<String> = files
        .iter()
        .filter(|f| f.has_bom)
        .map(|f| f.rel_path.clone())
        .collect();
    v.sort();
    v
}

/// Groups of paths that differ only by letter case — they collide on
/// case-insensitive filesystems (Windows/macOS defaults).
/// Returns (lowercased path, sorted distinct paths) sorted by key.
pub fn case_collisions(files: &[FileStat]) -> Vec<(String, Vec<String>)> {
    let mut map: HashMap<String, Vec<String>> = HashMap::new();
    for f in files {
        map.entry(f.rel_path.to_ascii_lowercase())
            .or_default()
            .push(f.rel_path.clone());
    }
    let mut out: Vec<(String, Vec<String>)> = map
        .into_iter()
        .filter(|(_, paths)| paths.len() > 1)
        .map(|(key, mut paths)| {
            paths.sort();
            paths.dedup();
            (key, paths)
        })
        .filter(|(_, paths)| paths.len() > 1)
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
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

#[derive(Debug, Default, Clone)]
pub struct DepCrosscheck {
    /// Declared in a manifest but no scanned import resolves to it.
    pub unused: Vec<crate::analysis::manifest::Dep>,
    /// Imported from an external package that no manifest declares.
    pub missing: Vec<crate::analysis::manifest::Dep>,
}

fn cargo_key(s: &str) -> String {
    s.trim()
        .trim_start_matches("r#")
        .to_ascii_lowercase()
        .replace('_', "-")
}

fn pip_key(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut last_dash = false;
    for c in s.trim().chars() {
        if matches!(c, '-' | '_' | '.') {
            if !last_dash {
                out.push('-');
            }
            last_dash = true;
        } else {
            out.push(c.to_ascii_lowercase());
            last_dash = false;
        }
    }
    out
}

const PY_STDLIB: [&str; 44] = [
    "abc",
    "argparse",
    "array",
    "bisect",
    "collections",
    "contextlib",
    "copy",
    "csv",
    "dataclasses",
    "datetime",
    "decimal",
    "email",
    "enum",
    "functools",
    "glob",
    "hashlib",
    "heapq",
    "http",
    "io",
    "itertools",
    "json",
    "logging",
    "math",
    "multiprocessing",
    "operator",
    "os",
    "pathlib",
    "queue",
    "random",
    "re",
    "selectors",
    "shutil",
    "signal",
    "socket",
    "string",
    "struct",
    "subprocess",
    "sys",
    "tempfile",
    "threading",
    "time",
    "typing",
    "unittest",
    "urllib",
];

const NODE_BUILTINS: [&str; 30] = [
    "assert",
    "async_hooks",
    "buffer",
    "child_process",
    "cluster",
    "console",
    "crypto",
    "dgram",
    "diagnostics_channel",
    "dns",
    "domain",
    "events",
    "fs",
    "http",
    "http2",
    "https",
    "inspector",
    "module",
    "net",
    "os",
    "path",
    "perf_hooks",
    "process",
    "querystring",
    "readline",
    "stream",
    "string_decoder",
    "timers",
    "tls",
    "url",
];

fn js_package(spec: &str) -> Option<String> {
    if spec.starts_with('.') || spec.starts_with('/') || spec.starts_with("@/") {
        return None;
    }
    let bare = spec.strip_prefix("node:").unwrap_or(spec);
    let mut parts = bare.split('/');
    let first = parts.next().unwrap_or("");
    if NODE_BUILTINS.contains(&first) {
        return None;
    }
    if let Some(scope) = first.strip_prefix('@') {
        let second = parts.next()?;
        return Some(format!("@{scope}/{second}").to_ascii_lowercase());
    }
    if first.is_empty() {
        return None;
    }
    Some(first.to_string())
}

/// Cross-check declared dependencies against external imports.
///
/// Heuristic by ecosystem (`cargo`, `npm`, `pip`, `go`): a declared dep
/// with no matching external import is reported unused (it may still be
/// used by macros, build scripts, types-only or CLI entry points), and
/// an external import with no manifest entry is reported missing.
/// Standard-library, builtin and locally-resolving imports are skipped.
/// Ecosystems without a manifest inventory (Java, C#, C/C++) are not
/// cross-checked.
pub fn dependency_crosscheck(
    files: &[FileStat],
    deps: &[crate::analysis::manifest::Dep],
    own_packages: &[String],
) -> DepCrosscheck {
    use crate::analysis::imports::resolve;
    let own_cargo: HashSet<String> = own_packages.iter().map(|s| cargo_key(s)).collect();
    let own_npm: HashSet<String> = own_packages
        .iter()
        .map(|s| s.to_ascii_lowercase())
        .collect();
    let own_pip: HashSet<String> = own_packages.iter().map(|s| pip_key(s)).collect();
    let own_go: Vec<String> = own_packages
        .iter()
        .filter(|s| s.contains('/'))
        .cloned()
        .collect();
    let mut rust_keys: HashSet<String> = HashSet::new();
    let mut npm_keys: HashSet<String> = HashSet::new();
    let mut pip_keys: HashSet<String> = HashSet::new();
    let mut go_paths: HashSet<String> = HashSet::new();
    let mut py_local_roots: HashSet<String> = HashSet::new();
    for f in files {
        if f.lang == "Python" {
            if let Some(first) = f.rel_path.split('/').next() {
                py_local_roots.insert(first.to_string());
            }
            let stem = f
                .rel_path
                .rsplit('/')
                .next()
                .unwrap_or("")
                .rsplitn(2, '.')
                .last()
                .unwrap_or("");
            if !stem.is_empty() {
                py_local_roots.insert(stem.to_string());
            }
        }
    }
    for f in files {
        for spec in &f.imports {
            if resolve(f, spec, files).is_some() {
                continue;
            }
            match f.lang.as_str() {
                "Rust" => {
                    if spec.starts_with("mod:") {
                        continue;
                    }
                    let first = spec.split("::").next().unwrap_or("").trim();
                    if matches!(
                        first,
                        "" | "crate" | "self" | "super" | "std" | "core" | "alloc"
                    ) {
                        continue;
                    }
                    if own_cargo.contains(&cargo_key(first)) {
                        continue;
                    }
                    rust_keys.insert(cargo_key(first));
                }
                "Python" => {
                    if spec.starts_with('.') {
                        continue;
                    }
                    let root = spec.split(['.', '/']).next().unwrap_or("").trim();
                    if root.is_empty() || PY_STDLIB.contains(&root) || py_local_roots.contains(root)
                    {
                        continue;
                    }
                    if own_pip.contains(&pip_key(root)) {
                        continue;
                    }
                    pip_keys.insert(pip_key(root));
                }
                "JavaScript" | "TypeScript" => {
                    if let Some(pkg) = js_package(spec) {
                        if !own_npm.contains(&pkg) {
                            npm_keys.insert(pkg);
                        }
                    }
                }
                "Go" => {
                    let first = spec.split('/').next().unwrap_or("");
                    let path = spec.trim();
                    let is_own = own_go
                        .iter()
                        .any(|o| path == o.as_str() || path.starts_with(&format!("{o}/")));
                    if first.contains('.') && !is_own {
                        go_paths.insert(path.to_string());
                    }
                }
                _ => {}
            }
        }
    }

    let declared = |eco: &str, key: fn(&str) -> String| -> HashSet<String> {
        deps.iter()
            .filter(|d| d.ecosystem == eco)
            .map(|d| key(&d.name))
            .collect()
    };
    let cargo_decl = declared("cargo", cargo_key);
    let npm_decl = declared("npm", |s| s.to_ascii_lowercase());
    let pip_decl = declared("pip", pip_key);
    let go_decl: Vec<String> = deps
        .iter()
        .filter(|d| d.ecosystem == "go")
        .map(|d| d.name.clone())
        .collect();

    let mut out = DepCrosscheck::default();
    let mut seen_unused: HashSet<(String, String, String)> = HashSet::new();
    for d in deps {
        let unused = match d.ecosystem.as_str() {
            "cargo" => !rust_keys.contains(&cargo_key(&d.name)),
            "npm" => !npm_keys.contains(&d.name.to_ascii_lowercase()),
            "pip" => !pip_keys.contains(&pip_key(&d.name)),
            "go" => !go_paths
                .iter()
                .any(|p| p == &d.name || p.starts_with(&format!("{}/", d.name))),
            _ => false,
        };
        if unused && seen_unused.insert((d.ecosystem.clone(), d.name.clone(), d.kind.clone())) {
            out.unused.push(d.clone());
        }
    }
    out.unused.sort_by(|a, b| {
        a.ecosystem
            .cmp(&b.ecosystem)
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.kind.cmp(&b.kind))
    });
    let mut missing = |eco: &str, keys: &HashSet<String>, decl: &HashSet<String>| {
        for k in keys {
            if !decl.contains(k) {
                out.missing.push(crate::analysis::manifest::Dep {
                    ecosystem: eco.to_string(),
                    name: k.clone(),
                    kind: "import".to_string(),
                });
            }
        }
    };
    missing("cargo", &rust_keys, &cargo_decl);
    missing("npm", &npm_keys, &npm_decl);
    missing("pip", &pip_keys, &pip_decl);
    for p in &go_paths {
        let covered = go_decl
            .iter()
            .any(|d| p == d || p.starts_with(&format!("{d}/")));
        if !covered {
            out.missing.push(crate::analysis::manifest::Dep {
                ecosystem: "go".to_string(),
                name: p.clone(),
                kind: "import".to_string(),
            });
        }
    }
    out.missing.sort_by(|a, b| {
        a.ecosystem
            .cmp(&b.ecosystem)
            .then_with(|| a.name.cmp(&b.name))
    });
    out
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
