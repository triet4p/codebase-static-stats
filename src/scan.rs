//! Filesystem scan: walk a tree (respecting `.gitignore`), classify each
//! text file and count lines / comments / markers, then aggregate.

use crate::lang::{detect, extension_of, LangDef};
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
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
}

impl FileStat {
    pub fn marker_total(&self) -> u32 {
        self.markers.iter().sum()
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
    pub errors: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ScanOptions {
    pub include_hidden: bool,
    pub respect_gitignore: bool,
    pub max_file_size: u64,
    /// Absolute path of the report being written; never count it as input.
    pub exclude: Option<PathBuf>,
}

impl Default for ScanOptions {
    fn default() -> Self {
        Self {
            include_hidden: false,
            respect_gitignore: true,
            max_file_size: DEFAULT_MAX_FILE_SIZE,
            exclude: None,
        }
    }
}

fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut h = DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

fn contains_ascii_ci(haystack: &str, needle: &str) -> bool {
    let n = needle.len();
    if n == 0 || haystack.len() < n {
        return n == 0;
    }
    haystack
        .as_bytes()
        .windows(n)
        .any(|w| w.eq_ignore_ascii_case(needle.as_bytes()))
}

/// Count one text file's lines into a `FileStat` (path fields set by caller).
pub fn count_text(content: &str, lang: LangDef) -> (u32, u32, u32, u32, [u32; 4], u32, usize) {
    let (mut lines, mut code, mut blank, mut comment) = (0u32, 0u32, 0u32, 0u32);
    let (mut markers, mut long_lines, mut max_len) = ([0u32; 4], 0u32, 0usize);
    let mut in_block = false;

    for raw in content.lines() {
        lines += 1;
        let line_len = raw.chars().count();
        max_len = max_len.max(line_len);
        if line_len > LONG_LINE_LIMIT {
            long_lines += 1;
        }
        for (i, m) in MARKERS.iter().enumerate() {
            if contains_ascii_ci(raw, m) {
                markers[i] += 1;
            }
        }

        let t = raw.trim();
        if t.is_empty() && !in_block {
            blank += 1;
            continue;
        }
        if in_block {
            match lang.block_comment.and_then(|(_, end)| t.rfind(end)) {
                Some(pos) => {
                    in_block = false;
                    // Code after the block end on the same line counts as code.
                    if t[pos + lang.block_comment.unwrap().1.len()..]
                        .trim()
                        .is_empty()
                    {
                        comment += 1;
                    } else {
                        code += 1;
                    }
                }
                None => comment += 1,
            }
            continue;
        }
        if lang.line_comments.iter().any(|c| t.starts_with(c)) {
            comment += 1;
            continue;
        }
        if let Some((start, end)) = lang.block_comment {
            if let Some(pos) = t.find(start) {
                // Block comment opens before any code on this line.
                if t[..pos].trim().is_empty() {
                    if !t[pos + start.len()..].contains(end) {
                        in_block = true;
                    }
                    comment += 1;
                    continue;
                }
            }
        }
        code += 1;
    }
    (lines, code, blank, comment, markers, long_lines, max_len)
}

fn is_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(8192).any(|&b| b == 0)
}

pub fn scan(root: &Path, opts: &ScanOptions) -> ScanReport {
    let mut report = ScanReport {
        root: root.to_path_buf(),
        files: Vec::new(),
        skipped_binary: 0,
        skipped_large: 0,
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
                report.skipped_binary += 1;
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
        let (lines, code, blank, comment, markers, long_lines, max_len) = count_text(&content, def);

        report.files.push(FileStat {
            rel_path: rel_str,
            lang: def.name.to_string(),
            ext: extension_of(path),
            bytes: bytes.len() as u64,
            lines,
            code,
            blank,
            comment,
            markers,
            long_lines,
            max_line_len: max_len,
            no_trailing_newline: !content.is_empty() && !content.ends_with('\n'),
            modified: meta.modified().ok(),
            top_dir,
            hash: hash_bytes(&bytes),
        });
    }
    report.files.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    report
}

// ---------- Aggregations (used by every report format) ----------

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
    }
    let mut v: Vec<_> = map.into_values().collect();
    v.sort_by(|a, b| b.code.cmp(&a.code).then(b.files.cmp(&a.files)));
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
    v.sort_by(|a, b| b.code.cmp(&a.code));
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
    v.sort_by(|a, b| b.2.cmp(&a.2));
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
                .iter()
                .next()
                .and_then(|p| files.iter().find(|f| &f.rel_path == p))
                .map(|f| f.bytes)
                .unwrap_or(0);
            let wasted = size * (g.len() as u64 - 1);
            (size, g, wasted)
        })
        .collect();
    v.sort_by(|a, b| b.2.cmp(&a.2));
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::detect;
    use std::path::Path;

    fn count(src: &str, file: &str) -> (u32, u32, u32, u32, [u32; 4], u32, usize) {
        count_text(src, detect(Path::new(file)))
    }

    #[test]
    fn counts_code_blank_and_line_comments() {
        let (lines, code, blank, comment, _, _, _) =
            count("fn main() {}\n\n// hi\nlet x = 1; // trail\n", "a.rs");
        assert_eq!((lines, code, blank, comment), (4, 2, 1, 1));
    }

    #[test]
    fn counts_block_comments_across_lines() {
        let (_, code, _, comment, _, _, _) = count("/* a\nb */\nlet x = 1;\n", "a.rs");
        assert_eq!((code, comment), (1, 2));
        let (_, code, _, comment, _, _, _) = count("/* one-liner */\nlet x = 1;\n", "a.rs");
        assert_eq!((code, comment), (1, 1));
    }

    #[test]
    fn finds_markers_case_insensitively() {
        let (_, _, _, _, markers, _, _) = count("// todo: fix\n// FIXME now\ncode\n", "a.rs");
        assert_eq!(markers, [1, 1, 0, 0]);
    }

    #[test]
    fn flags_long_lines() {
        let long = "x".repeat(LONG_LINE_LIMIT + 1);
        let (_, _, _, _, _, long_lines, max_len) = count(&format!("{long}\n"), "a.rs");
        assert_eq!(long_lines, 1);
        assert_eq!(max_len, LONG_LINE_LIMIT + 1);
    }
}
