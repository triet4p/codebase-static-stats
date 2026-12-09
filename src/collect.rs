//! Filesystem scan: walk a tree (respecting `.gitignore`), classify each
//! text file and count lines / comments / markers and collect manifests.

use crate::analysis::clones::shingles;
use crate::analysis::imports::extract_imports;
use crate::analysis::lines::{analyze_text, normalized_lines, normalized_lines_type2, FnSpan};
use crate::analysis::manifest::{own_package_name, parse_manifest, Dep};
use crate::languages::is_test_file;
use crate::languages::{detect, extension_of};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub const MARKERS: [&str; 4] = ["TODO", "FIXME", "HACK", "XXX"];
pub const LONG_LINE_LIMIT: usize = 120;
pub const DEFAULT_MAX_FILE_SIZE: u64 = 5 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct FileStat {
    pub rel_path: String,
    pub lang: String,
    pub ext: String,
    pub bytes: u64,
    pub lines: u32,
    pub code: u32,
    pub blank: u32,
    pub comment: u32,
    pub markers: [u32; 4],
    pub long_lines: u32,
    pub max_line_len: usize,
    pub no_trailing_newline: bool,
    pub modified: Option<SystemTime>,
    pub top_dir: String,
    pub hash: u64,
    pub is_test: bool,
    pub functions: Vec<FnSpan>,
    pub crlf_lines: u32,
    pub lf_lines: u32,
    pub tab_lines: u32,
    pub space_lines: u32,
    pub clone_shingles: Vec<u64>,
    pub clone_lines: u32,
    pub clone_shingles_type2: Vec<u64>,
    pub asserts: u32,
    pub has_license: bool,
    pub is_generated: bool,
    pub is_minified: bool,
    pub has_bom: bool,
    pub imports: Vec<String>,
}

impl FileStat {
    pub fn marker_total(&self) -> u32 {
        self.markers.iter().sum()
    }
    pub fn fn_count(&self) -> usize {
        self.functions.len()
    }
    pub fn is_empty(&self) -> bool {
        self.bytes == 0
    }
}

#[derive(Debug)]
pub struct ScanReport {
    pub root: PathBuf,
    pub files: Vec<FileStat>,
    pub skipped_binary: u32,
    pub skipped_large: u32,
    pub skipped_invalid_utf8: u32,
    pub dependencies: Vec<Dep>,
    pub own_packages: Vec<String>,
    pub empty_dirs: Vec<String>,
    pub git: Option<crate::analysis::git::GitReport>,
    pub errors: Vec<String>,
}

/// One scanned repository inside a multi-repo run.
#[derive(Debug)]
pub struct RepoScan {
    pub label: String,
    pub source: String,
    pub report: ScanReport,
}

/// A repo input that could not be obtained (e.g. clone failure).
/// The run continues with the remaining repos; failures are listed
/// in every report format.
#[derive(Debug, Clone)]
pub struct RepoFailure {
    pub label: String,
    pub source: String,
    pub error: String,
}

/// Result of scanning several repos/folders in one run.
#[derive(Debug)]
pub struct MultiReport {
    pub repos: Vec<RepoScan>,
    pub failures: Vec<RepoFailure>,
}

/// Synthetic combined report for cross-repo totals/overview only:
/// file paths prefixed with the repo label, `top_dir` set to the
/// label. Per-repo analysis (imports, clones, git) stays in each
/// `RepoScan`; never resolve imports on the merged file list.
pub fn merged_report(multi: &MultiReport) -> ScanReport {
    let mut files = Vec::new();
    let mut dependencies = Vec::new();
    let mut own_packages: Vec<String> = Vec::new();
    let mut empty_dirs = Vec::new();
    let mut errors = Vec::new();
    let (mut skipped_binary, mut skipped_large, mut skipped_invalid_utf8) = (0, 0, 0);
    for repo in &multi.repos {
        let r = &repo.report;
        skipped_binary += r.skipped_binary;
        skipped_large += r.skipped_large;
        skipped_invalid_utf8 += r.skipped_invalid_utf8;
        for f in &r.files {
            let mut f = f.clone();
            f.rel_path = format!("{}/{}", repo.label, f.rel_path);
            f.top_dir = repo.label.clone();
            files.push(f);
        }
        dependencies.extend(r.dependencies.iter().cloned());
        for p in &r.own_packages {
            if !own_packages.contains(p) {
                own_packages.push(p.clone());
            }
        }
        for d in &r.empty_dirs {
            empty_dirs.push(format!("{}/{}", repo.label, d));
        }
        for e in &r.errors {
            errors.push(format!("{}: {e}", repo.label));
        }
    }
    files.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    empty_dirs.sort();
    ScanReport {
        root: PathBuf::from("(multiple repositories)"),
        files,
        skipped_binary,
        skipped_large,
        skipped_invalid_utf8,
        dependencies,
        own_packages,
        empty_dirs,
        git: None,
        errors,
    }
}

#[derive(Debug, Clone)]
pub struct ScanOptions {
    pub include_hidden: bool,
    pub respect_gitignore: bool,
    pub max_file_size: u64,
    /// Absolute path of the report being written; never count it as input.
    pub exclude: Option<PathBuf>,
    /// Relative path patterns (from config/CLI): a bare name matches
    /// any path component, `a/b` matches that prefix, `*` is a wildcard.
    pub exclude_paths: Vec<String>,
    /// Language names to skip entirely (case-insensitive).
    pub exclude_languages: Vec<String>,
    pub use_git: bool,
    pub git_since: Option<String>,
}

impl Default for ScanOptions {
    fn default() -> Self {
        Self {
            include_hidden: false,
            respect_gitignore: true,
            max_file_size: DEFAULT_MAX_FILE_SIZE,
            exclude: None,
            exclude_paths: Vec::new(),
            exclude_languages: Vec::new(),
            use_git: true,
            git_since: None,
        }
    }
}

fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut h = DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

fn is_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(8192).any(|&b| b == 0)
}

fn wildcard_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star, mut retry) = (usize::MAX, 0usize);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '*' || p[pi] == t[ti]) {
            if p[pi] == '*' {
                star = pi;
                retry = ti;
                pi += 1;
                continue;
            }
            pi += 1;
            ti += 1;
        } else if star != usize::MAX {
            pi = star + 1;
            retry += 1;
            ti = retry;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

fn excluded_path(rel: &str, patterns: &[String]) -> bool {
    for raw in patterns {
        let p = raw.trim().trim_start_matches("./").trim_end_matches('/');
        if p.is_empty() {
            continue;
        }
        if p.contains('*') {
            if wildcard_match(p, rel) {
                return true;
            }
            for (i, c) in rel.char_indices() {
                if c == '/' && wildcard_match(p, &rel[i + 1..]) {
                    return true;
                }
            }
        } else if !p.contains('/') {
            if rel.split('/').any(|component| component == p) {
                return true;
            }
        } else if rel == p || rel.starts_with(&format!("{p}/")) {
            return true;
        }
    }
    false
}

fn excluded_language(lang: &str, patterns: &[String]) -> bool {
    patterns.iter().any(|p| p.trim().eq_ignore_ascii_case(lang))
}

#[derive(Debug, Default)]
struct FileOutcome {
    stat: Option<FileStat>,
    deps: Vec<Dep>,
    own_packages: Option<String>,
    error: Option<String>,
    skipped_binary: bool,
    skipped_large: bool,
    skipped_invalid: bool,
}

/// Process one candidate file: everything after the tree walk.
/// Pure per-file work, safe to run on a thread pool.
fn process_file(
    path: &Path,
    root: &Path,
    opts: &ScanOptions,
    exclude_canon: &Option<PathBuf>,
) -> FileOutcome {
    let mut out = FileOutcome::default();
    if let Some(ex) = exclude_canon {
        if std::fs::canonicalize(path).ok().as_ref() == Some(ex) {
            return out;
        }
    }
    let rel_early = path.strip_prefix(root).unwrap_or(path);
    let rel_str_early = rel_early.to_string_lossy().replace('\\', "/");
    if excluded_path(&rel_str_early, &opts.exclude_paths) {
        return out;
    }
    let def_early = detect(path);
    if excluded_language(def_early.name, &opts.exclude_languages) {
        return out;
    }
    let meta = match std::fs::metadata(path) {
        Ok(m) => m,
        Err(e) => {
            out.error = Some(format!("{}: {e}", path.display()));
            return out;
        }
    };
    if meta.len() > opts.max_file_size {
        out.skipped_large = true;
        return out;
    }
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            out.error = Some(format!("{}: {e}", path.display()));
            return out;
        }
    };
    if is_binary(&bytes) {
        out.skipped_binary = true;
        return out;
    }
    let content = match String::from_utf8(bytes.clone()) {
        Ok(c) => c,
        Err(_) => {
            out.skipped_invalid = true;
            return out;
        }
    };
    let rel = path.strip_prefix(root).unwrap_or(path);
    let rel_str = rel.to_string_lossy().replace('\\', "/");
    let top_dir = rel_str
        .split('/')
        .next()
        .filter(|_| rel_str.contains('/'))
        .unwrap_or("(root)")
        .to_string();
    let def = detect(path);
    let st = analyze_text(&content, def);
    let is_test = is_test_file(&rel_str);
    let norm = normalized_lines(&content, def);
    let clone_lines = norm.len() as u32;
    let clone_shingles = shingles(&norm);
    let clone_shingles_type2 = shingles(&normalized_lines_type2(&content, def));
    let imports = extract_imports(&content, def);
    out.deps = parse_manifest(path, &content);
    out.own_packages = own_package_name(path, &content);
    out.stat = Some(FileStat {
        rel_path: rel_str,
        lang: def.name.to_string(),
        ext: extension_of(path),
        bytes: bytes.len() as u64,
        lines: st.lines,
        code: st.code,
        blank: st.blank,
        comment: st.comment,
        markers: st.markers,
        long_lines: st.long_lines,
        max_line_len: st.max_line_len,
        no_trailing_newline: !content.is_empty() && !content.ends_with('\n'),
        modified: meta.modified().ok(),
        top_dir,
        hash: hash_bytes(&bytes),
        is_test,
        functions: st.functions,
        crlf_lines: st.crlf_lines,
        lf_lines: st.lf_lines,
        tab_lines: st.tab_lines,
        space_lines: st.space_lines,
        clone_shingles,
        clone_lines,
        clone_shingles_type2,
        asserts: st.asserts,
        has_license: st.has_license,
        is_generated: st.is_generated,
        is_minified: st.is_minified,
        has_bom: st.has_bom,
        imports,
    });
    out
}

pub fn scan(root: &Path, opts: &ScanOptions) -> ScanReport {
    let mut report = ScanReport {
        root: root.to_path_buf(),
        files: Vec::new(),
        skipped_binary: 0,
        skipped_large: 0,
        skipped_invalid_utf8: 0,
        dependencies: Vec::new(),
        own_packages: Vec::new(),
        empty_dirs: Vec::new(),
        git: None,
        errors: Vec::new(),
    };

    let mut builder = ignore::WalkBuilder::new(root);
    builder
        .hidden(!opts.include_hidden)
        .git_ignore(opts.respect_gitignore)
        .git_global(opts.respect_gitignore)
        .git_exclude(opts.respect_gitignore)
        .follow_links(false);
    // Canonicalize once: entry paths may be relative while the excluded
    // output path is absolute (or vice versa).
    let exclude_canon = opts
        .exclude
        .as_ref()
        .and_then(|p| std::fs::canonicalize(p).ok());

    let mut dirs_seen: std::collections::HashSet<PathBuf> = std::collections::HashSet::new();
    let mut nonempty_dirs: std::collections::HashSet<PathBuf> = std::collections::HashSet::new();
    let mut paths: Vec<PathBuf> = Vec::new();
    for entry in builder.build() {
        let entry = match entry {
            Ok(e) => e,
            Err(e) => {
                report.errors.push(e.to_string());
                continue;
            }
        };
        let path = entry.path().to_path_buf();
        if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            dirs_seen.insert(path);
            continue;
        }
        if !entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
            continue;
        }
        let mut anc = path.parent().map(|p| p.to_path_buf());
        while let Some(a) = anc {
            let done = a == root;
            nonempty_dirs.insert(a.clone());
            if done {
                break;
            }
            anc = a.parent().map(|p| p.to_path_buf());
        }
        paths.push(path);
    }
    report.empty_dirs = dirs_seen
        .difference(&nonempty_dirs)
        .filter_map(|d| {
            let rel = d.strip_prefix(root).ok()?;
            if rel.as_os_str().is_empty() {
                None
            } else {
                Some(rel.to_string_lossy().replace('\\', "/"))
            }
        })
        .collect();
    report.empty_dirs.sort();

    // Per-file analysis in parallel chunks (std threads only); results
    // are merged in chunk order and files are sorted by path below, so
    // reports stay deterministic.
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .min(8);
    let outcomes: Vec<FileOutcome> = if threads <= 1 || paths.len() < 32 {
        paths
            .iter()
            .map(|p| process_file(p, root, opts, &exclude_canon))
            .collect()
    } else {
        let chunk_size = paths.len().div_ceil(threads);
        let mut collected: Vec<FileOutcome> = Vec::new();
        std::thread::scope(|scope| {
            let mut handles = Vec::new();
            for chunk in paths.chunks(chunk_size) {
                let exclude_chunk = exclude_canon.clone();
                handles.push(scope.spawn(move || {
                    chunk
                        .iter()
                        .map(|p| process_file(p, root, opts, &exclude_chunk))
                        .collect::<Vec<FileOutcome>>()
                }));
            }
            for h in handles {
                if let Ok(mut v) = h.join() {
                    collected.append(&mut v);
                }
            }
        });
        collected
    };
    for o in outcomes {
        if o.skipped_binary {
            report.skipped_binary += 1;
        }
        if o.skipped_large {
            report.skipped_large += 1;
        }
        if o.skipped_invalid {
            report.skipped_invalid_utf8 += 1;
        }
        if let Some(e) = o.error {
            report.errors.push(e);
        }
        report.dependencies.extend(o.deps);
        if let Some(name) = o.own_packages {
            if !report.own_packages.contains(&name) {
                report.own_packages.push(name);
            }
        }
        if let Some(f) = o.stat {
            report.files.push(f);
        }
    }
    if opts.use_git {
        let blame_paths: Vec<String> = report
            .files
            .iter()
            .filter(|f| f.marker_total() > 0)
            .map(|f| f.rel_path.clone())
            .collect();
        report.git = crate::analysis::git::collect(root, opts.git_since.as_deref(), &blame_paths);
    }
    report.files.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    report.dependencies.sort_by(|a, b| {
        (a.ecosystem.as_str(), a.name.as_str(), a.kind.as_str()).cmp(&(
            b.ecosystem.as_str(),
            b.name.as_str(),
            b.kind.as_str(),
        ))
    });
    report
}
