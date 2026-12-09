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
    pub git: Option<crate::analysis::git::GitReport>,
    pub errors: Vec<String>,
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

pub fn scan(root: &Path, opts: &ScanOptions) -> ScanReport {
    let mut report = ScanReport {
        root: root.to_path_buf(),
        files: Vec::new(),
        skipped_binary: 0,
        skipped_large: 0,
        skipped_invalid_utf8: 0,
        dependencies: Vec::new(),
        own_packages: Vec::new(),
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

    for entry in builder.build() {
        let entry = match entry {
            Ok(e) => e,
            Err(e) => {
                report.errors.push(e.to_string());
                continue;
            }
        };
        if !entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
            continue;
        }
        let path = entry.path();
        if let Some(ex) = &exclude_canon {
            if std::fs::canonicalize(path).ok().as_ref() == Some(ex) {
                continue;
            }
        }
        let rel_early = path.strip_prefix(root).unwrap_or(path);
        let rel_str_early = rel_early.to_string_lossy().replace('\\', "/");
        if excluded_path(&rel_str_early, &opts.exclude_paths) {
            continue;
        }
        let def_early = detect(path);
        if excluded_language(def_early.name, &opts.exclude_languages) {
            continue;
        }
        let meta = match entry.metadata() {
            Ok(m) => m,
            Err(e) => {
                report.errors.push(format!("{}: {e}", path.display()));
                continue;
            }
        };
        if meta.len() > opts.max_file_size {
            report.skipped_large += 1;
            continue;
        }
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) => {
                report.errors.push(format!("{}: {e}", path.display()));
                continue;
            }
        };
        if is_binary(&bytes) {
            report.skipped_binary += 1;
            continue;
        }
        let content = match String::from_utf8(bytes.clone()) {
            Ok(c) => c,
            Err(_) => {
                report.skipped_invalid_utf8 += 1;
                continue;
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
        report.dependencies.extend(parse_manifest(path, &content));
        if let Some(name) = own_package_name(path, &content) {
            if !report.own_packages.contains(&name) {
                report.own_packages.push(name);
            }
        }

        report.files.push(FileStat {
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
            imports,
        });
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
