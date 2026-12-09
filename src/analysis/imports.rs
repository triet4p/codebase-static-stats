//! Import extraction and coupling graph.
//!
//! Supported languages (extraction by line/keyword scanning, then a
//! best-effort resolution of the specifier to a scanned file):
//! Rust (`use`, `mod`, `extern crate`), Python (`import`, `from`),
//! JavaScript/TypeScript (`import`, `export ... from`, `require`,
//! dynamic `import()`), Go (`import` single/block), Java (`import`),
//! C# (`using`), C/C++ (`#include "..."` only — `<...>` system headers
//! are not counted). All other languages produce no imports.

use crate::analysis::lines::find_word;
use crate::collect::FileStat;
use crate::languages::LangDef;
use std::collections::{HashMap, HashSet};

pub const SUPPORTED_LANGUAGES: [&str; 10] = [
    "Rust",
    "Python",
    "JavaScript",
    "TypeScript",
    "Go",
    "Java",
    "C#",
    "C",
    "C++",
    "C/C++ Header",
];

fn find_word_all(haystack: &str, word: &str) -> Vec<usize> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(rel) = find_word(&haystack[from..], word) {
        out.push(from + rel);
        from += rel + word.len();
    }
    out
}

/// Read the quoted string starting at or after `start` (the next `"` or
/// `'`), returning (value, index just past the closing quote).
fn quoted_after(content: &str, start: usize) -> Option<(String, usize)> {
    let bytes = content.as_bytes();
    let mut i = start;
    while i < bytes.len() && bytes[i] != b'"' && bytes[i] != b'\'' {
        i += 1;
    }
    if i >= bytes.len() {
        return None;
    }
    let quote = bytes[i];
    let value_start = i + 1;
    let mut j = value_start;
    while j < bytes.len() {
        if bytes[j] == b'\\' {
            j += 2;
            continue;
        }
        if bytes[j] == quote {
            return Some((
                String::from_utf8_lossy(&bytes[value_start..j]).into_owned(),
                j + 1,
            ));
        }
        j += 1;
    }
    None
}

fn dedup(v: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    v.into_iter().filter(|s| seen.insert(s.clone())).collect()
}

pub fn extract_imports(content: &str, lang: LangDef) -> Vec<String> {
    match lang.name {
        "Rust" => extract_rust(content),
        "Python" => extract_python(content),
        "JavaScript" | "TypeScript" => extract_js(content),
        "Go" => extract_go(content),
        "Java" => extract_line_prefixed(content, "import "),
        "C#" => extract_csharp(content),
        "C" | "C++" | "C/C++ Header" => extract_include(content),
        _ => Vec::new(),
    }
}

fn extract_rust(content: &str) -> Vec<String> {
    let mut out = Vec::new();
    for raw in content.lines() {
        let t = raw.trim();
        let t = t.strip_prefix("pub ").unwrap_or(t).trim_start();
        if let Some(rest) = t.strip_prefix("use ") {
            let spec = rest
                .split([';', '{'])
                .next()
                .unwrap_or("")
                .split(" as ")
                .next()
                .unwrap_or("")
                .trim()
                .trim_end_matches(':')
                .trim_end_matches("::*");
            if !spec.is_empty() {
                out.push(spec.to_string());
            }
        } else if let Some(rest) = t.strip_prefix("mod ") {
            // `mod name;` declares a file module; `mod name { ... }` is inline.
            if rest.contains(';') {
                if let Some(name) = rest.split_whitespace().next() {
                    out.push(format!("mod:{}", name.trim_end_matches(';')));
                }
            }
        } else if let Some(rest) = t.strip_prefix("extern crate ") {
            if let Some(name) = rest.trim_end_matches(';').split_whitespace().next() {
                out.push(name.to_string());
            }
        }
    }
    dedup(out)
}

fn extract_python(content: &str) -> Vec<String> {
    let mut out = Vec::new();
    for raw in content.lines() {
        let t = raw.trim();
        if let Some(rest) = t.strip_prefix("import ") {
            for part in rest.split(',') {
                let name = part.trim().split(" as ").next().unwrap_or("").trim();
                if !name.is_empty() {
                    out.push(name.to_string());
                }
            }
        } else if let Some(rest) = t.strip_prefix("from ") {
            if let Some(spec) = rest.split_whitespace().next() {
                out.push(spec.to_string());
            }
        }
    }
    dedup(out)
}

fn extract_js(content: &str) -> Vec<String> {
    let mut found: Vec<(usize, String)> = Vec::new();
    for kw in ["import", "export", "require"] {
        for pos in find_word_all(content, kw) {
            let after = pos + kw.len();
            let window_end = (after + 500).min(content.len());
            let window = &content[after..window_end];
            match kw {
                "require" => {
                    let w = window.trim_start();
                    if let Some(rest) = w.strip_prefix('(') {
                        let start = window_end - rest.len();
                        if let Some((spec, _)) = quoted_after(content, start) {
                            found.push((pos, spec));
                        }
                    }
                }
                "import" => {
                    let semi = window.find(';').unwrap_or(window.len());
                    if let Some((spec, end)) = quoted_after(content, after) {
                        if end <= after + semi {
                            found.push((pos, spec));
                        }
                    }
                }
                _ => {
                    if let Some(fpos) = find_word(window, "from") {
                        if let Some((spec, _)) = quoted_after(content, after + fpos) {
                            found.push((pos, spec));
                        }
                    }
                }
            }
        }
    }
    found.sort_by_key(|(p, _)| *p);
    dedup(found.into_iter().map(|(_, s)| s).collect())
}

fn extract_go(content: &str) -> Vec<String> {
    let mut out = Vec::new();
    for pos in find_word_all(content, "import") {
        let rest = content[pos + "import".len()..].trim_start();
        if let Some(mut block) = rest.strip_prefix('(') {
            loop {
                block = block.trim_start();
                if block.starts_with(')') || block.is_empty() {
                    break;
                }
                match quoted_after(block, 0) {
                    Some((spec, end)) => {
                        out.push(spec);
                        block = &block[end..];
                        // Skip alias tail up to the next quote or ')'.
                        if let Some(nl) = block.find('\n') {
                            block = &block[nl + 1..];
                        }
                    }
                    None => break,
                }
            }
        } else if let Some((spec, _)) = quoted_after(rest, 0) {
            out.push(spec);
        }
    }
    dedup(out)
}

fn extract_line_prefixed(content: &str, prefix: &str) -> Vec<String> {
    let mut out = Vec::new();
    for raw in content.lines() {
        let t = raw.trim();
        if let Some(rest) = t.strip_prefix(prefix) {
            let rest = rest.strip_prefix("static ").unwrap_or(rest);
            if let Some(spec) = rest.split_whitespace().next() {
                let spec = spec.trim_end_matches(';');
                if !spec.is_empty() {
                    out.push(spec.to_string());
                }
            }
        }
    }
    dedup(out)
}

fn extract_csharp(content: &str) -> Vec<String> {
    let mut out = Vec::new();
    for raw in content.lines() {
        let t = raw.trim();
        if let Some(rest) = t.strip_prefix("using ") {
            if rest.starts_with('(') || rest.starts_with("var ") {
                continue;
            }
            let spec = match rest.rfind('=') {
                Some(eq) => rest[eq + 1..].trim().trim_end_matches(';').trim(),
                None => rest.trim().trim_end_matches(';'),
            };
            if !spec.is_empty() {
                out.push(spec.to_string());
            }
        }
    }
    dedup(out)
}

fn extract_include(content: &str) -> Vec<String> {
    let mut out = Vec::new();
    for raw in content.lines() {
        let t = raw.trim();
        if let Some(rest) = t.strip_prefix("#include") {
            let rest = rest.trim_start();
            if let Some(inner) = rest.strip_prefix('"') {
                if let Some(end) = inner.find('"') {
                    out.push(inner[..end].to_string());
                }
            }
            // <...> system headers are intentionally not counted.
        }
    }
    dedup(out)
}

// ---------- Resolution ----------

const EXTS: [&str; 11] = [
    "", ".rs", ".py", ".ts", ".tsx", ".js", ".jsx", ".mjs", ".cjs", ".go", ".java",
];
const INDEX_FILES: [&str; 6] = [
    "mod.rs",
    "index.ts",
    "index.tsx",
    "index.js",
    "index.jsx",
    "__init__.py",
];

fn dir_of(rel: &str) -> String {
    match rel.rfind('/') {
        Some(i) => rel[..i].to_string(),
        None => String::new(),
    }
}

fn join_norm(base: &str, spec: &str) -> String {
    let mut parts: Vec<&str> = if base.is_empty() {
        Vec::new()
    } else {
        base.split('/').collect()
    };
    for seg in spec.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

fn exact_candidate(path: &str, files: &[FileStat]) -> Option<String> {
    for ext in EXTS {
        let cand = format!("{path}{ext}");
        if files.iter().any(|f| f.rel_path == cand) {
            return Some(cand);
        }
    }
    for idx in INDEX_FILES {
        let cand = format!("{path}/{idx}");
        if files.iter().any(|f| f.rel_path == cand) {
            return Some(cand);
        }
    }
    None
}

fn suffix_candidate(path: &str, files: &[FileStat]) -> Option<String> {
    let mut hits: Vec<&str> = Vec::new();
    for f in files {
        let rel = f.rel_path.as_str();
        for ext in EXTS {
            let cand = format!("{path}{ext}");
            if rel == cand || rel.ends_with(&format!("/{cand}")) {
                hits.push(&f.rel_path);
                break;
            }
        }
        for idx in INDEX_FILES {
            let cand = format!("{path}/{idx}");
            if rel == cand || rel.ends_with(&format!("/{cand}")) {
                hits.push(&f.rel_path);
                break;
            }
        }
    }
    hits.sort_by_key(|p| (p.len(), *p));
    hits.first().map(|s| s.to_string())
}

fn best_of(path: &str, files: &[FileStat]) -> Option<String> {
    exact_candidate(path, files).or_else(|| suffix_candidate(path, files))
}

/// Resolve a Rust `::` path by trying progressively shorter prefixes,
/// since `use` paths name items (crate::a::A) rather than modules.
fn rust_resolve(path: &str, files: &[FileStat]) -> Option<String> {
    let segs: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    for end in (1..=segs.len()).rev() {
        if let Some(m) = suffix_candidate(&segs[..end].join("/"), files) {
            return Some(m);
        }
    }
    None
}

pub fn resolve(from: &FileStat, spec: &str, files: &[FileStat]) -> Option<String> {
    let dir = dir_of(&from.rel_path);
    if let Some(name) = spec.strip_prefix("mod:") {
        return best_of(&join_norm(&dir, name), files);
    }
    match from.lang.as_str() {
        "Rust" => {
            if let Some(rest) = spec.strip_prefix("crate::") {
                rust_resolve(&rest.replace("::", "/"), files)
            } else if let Some(rest) = spec.strip_prefix("self::") {
                let path = rest.replace("::", "/");
                best_of(&join_norm(&dir, &path), files).or_else(|| rust_resolve(&path, files))
            } else if let Some(rest) = spec.strip_prefix("super::") {
                let parent = dir
                    .rsplit_once('/')
                    .map(|(p, _)| p.to_string())
                    .unwrap_or_default();
                let path = rest.replace("::", "/");
                best_of(&join_norm(&parent, &path), files).or_else(|| rust_resolve(&path, files))
            } else {
                let path = spec.replace("::", "/");
                exact_candidate(&join_norm(&dir, &path), files)
                    .or_else(|| rust_resolve(&path, files))
            }
        }
        "Python" => {
            if let Some(rest) = spec.strip_prefix('.') {
                let dots = spec.len() - spec.trim_start_matches('.').len();
                let mut base = dir.clone();
                for _ in 1..dots {
                    base = base
                        .rsplit_once('/')
                        .map(|(p, _)| p.to_string())
                        .unwrap_or_default();
                }
                let target = join_norm(&base, &rest.replace('.', "/"));
                best_of(&target, files)
            } else {
                best_of(&spec.replace('.', "/"), files)
            }
        }
        "JavaScript" | "TypeScript" => {
            if spec.starts_with("./") || spec.starts_with("../") {
                exact_candidate(&join_norm(&dir, spec), files)
            } else if let Some(rest) = spec.strip_prefix("@/") {
                suffix_candidate(rest, files)
            } else {
                None
            }
        }
        "Go" => {
            if !spec.contains('/') {
                return None;
            }
            let segs: Vec<&str> = spec.split('/').collect();
            for take in (1..=segs.len()).rev() {
                let suffix = segs[segs.len() - take..].join("/");
                let mut hits: Vec<&str> = files
                    .iter()
                    .map(|f| f.rel_path.as_str())
                    .filter(|rel| {
                        let d = dir_of(rel);
                        d == suffix || d.ends_with(&format!("/{suffix}"))
                    })
                    .collect();
                if !hits.is_empty() {
                    hits.sort();
                    return Some(hits[0].to_string());
                }
            }
            None
        }
        "Java" => suffix_candidate(&spec.replace('.', "/"), files),
        "C#" => {
            let last = spec.rsplit('.').next().unwrap_or(spec);
            let mut hits: Vec<&str> = files
                .iter()
                .map(|f| f.rel_path.as_str())
                .filter(|rel| {
                    let stem = rel.rsplit('/').next().unwrap_or(rel);
                    stem.strip_suffix(".cs").unwrap_or(stem) == last
                })
                .collect();
            hits.sort_by_key(|p| (p.len(), *p));
            hits.first().map(|s| s.to_string())
        }
        "C" | "C++" | "C/C++ Header" => {
            exact_candidate(&join_norm(&dir, spec), files).or_else(|| suffix_candidate(spec, files))
        }
        _ => None,
    }
}

// ---------- Graph ----------

#[derive(Debug, Clone)]
pub struct ResolvedEdge {
    pub from: String,
    pub to: String,
    pub spec: String,
}

#[derive(Debug, Default)]
pub struct ImportGraph {
    pub internal: Vec<ResolvedEdge>,
    /// (from_file, spec) pairs that did not resolve to a scanned file.
    pub external: Vec<(String, String)>,
    pub cycles: Vec<Vec<String>>,
    /// Internal edges with both ends in the same package.
    pub intra_edges: usize,
    /// Internal edges crossing a package boundary.
    pub inter_edges: usize,
    pub packages: Vec<crate::analysis::packages::PackageSummary>,
    /// Aggregated (from_package, to_package, count) for every package
    /// pair including the diagonal (intra-package), sorted by names.
    pub package_matrix: Vec<(String, String, u32)>,
    pub package_cycles: Vec<Vec<String>>,
}

impl ImportGraph {
    pub fn internal_count(&self) -> usize {
        self.internal.len()
    }
    pub fn external_count(&self) -> usize {
        self.external.len()
    }
    pub fn has_imports(&self) -> bool {
        !self.internal.is_empty() || !self.external.is_empty()
    }

    /// inter / (intra + inter) over resolved internal edges.
    pub fn inter_ratio(&self) -> f64 {
        let denom = (self.intra_edges + self.inter_edges) as f64;
        if denom == 0.0 {
            0.0
        } else {
            self.inter_edges as f64 / denom
        }
    }

    /// Strongest cross-package pairs (from != to), count descending.
    pub fn package_pairs(&self, n: usize) -> Vec<(String, String, u32)> {
        let mut v: Vec<(String, String, u32)> = self
            .package_matrix
            .iter()
            .filter(|(a, b, _)| a != b)
            .cloned()
            .collect();
        v.sort_by(|x, y| {
            y.2.cmp(&x.2)
                .then_with(|| x.0.cmp(&y.0))
                .then_with(|| x.1.cmp(&y.1))
        });
        v.truncate(n);
        v
    }

    /// Package pairs depending on each other in both directions:
    /// (a, b, a->b count, b->a count) with a < b.
    pub fn bidirectional_package_pairs(&self) -> Vec<(String, String, u32, u32)> {
        let counts: HashMap<(&str, &str), u32> = self
            .package_matrix
            .iter()
            .map(|(a, b, c)| ((a.as_str(), b.as_str()), *c))
            .collect();
        let mut v: Vec<(String, String, u32, u32)> = Vec::new();
        for (a, b, ab) in &self.package_matrix {
            if a < b {
                if let Some(ba) = counts.get(&(b.as_str(), a.as_str())) {
                    v.push((a.clone(), b.clone(), *ab, *ba));
                }
            }
        }
        v.sort_by(|x, y| {
            y.2.min(y.3)
                .cmp(&x.2.min(x.3))
                .then_with(|| x.0.cmp(&y.0))
                .then_with(|| x.1.cmp(&y.1))
        });
        v
    }

    fn counts(&self, key: fn(&ResolvedEdge) -> &str) -> Vec<(String, u32)> {
        let mut m: HashMap<&str, u32> = HashMap::new();
        for e in &self.internal {
            *m.entry(key(e)).or_default() += 1;
        }
        let mut v: Vec<(String, u32)> = m.into_iter().map(|(k, c)| (k.to_string(), c)).collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        v
    }

    pub fn fan_in(&self, n: usize) -> Vec<(String, u32)> {
        self.counts(|e| &e.to).into_iter().take(n).collect()
    }
    pub fn fan_out(&self, n: usize) -> Vec<(String, u32)> {
        self.counts(|e| &e.from).into_iter().take(n).collect()
    }

    pub fn top_pairs(&self, n: usize) -> Vec<(String, String, u32)> {
        let mut m: HashMap<(&str, &str), u32> = HashMap::new();
        for e in &self.internal {
            *m.entry((e.from.as_str(), e.to.as_str())).or_default() += 1;
        }
        let mut v: Vec<(String, String, u32)> = m
            .into_iter()
            .map(|((a, b), c)| (a.to_string(), b.to_string(), c))
            .collect();
        v.sort_by(|a, b| {
            b.2.cmp(&a.2)
                .then_with(|| a.0.cmp(&b.0))
                .then_with(|| a.1.cmp(&b.1))
        });
        v.truncate(n);
        v
    }

    pub fn external_specs(&self, n: usize) -> Vec<(String, u32)> {
        let mut m: HashMap<&str, u32> = HashMap::new();
        for (_, spec) in &self.external {
            *m.entry(spec.as_str()).or_default() += 1;
        }
        let mut v: Vec<(String, u32)> = m.into_iter().map(|(k, c)| (k.to_string(), c)).collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        v.truncate(n);
        v
    }
}

pub fn build_graph(files: &[FileStat]) -> ImportGraph {
    let mut g = ImportGraph::default();
    for f in files {
        for spec in &f.imports {
            match resolve(f, spec, files) {
                Some(to) => g.internal.push(ResolvedEdge {
                    from: f.rel_path.clone(),
                    to,
                    spec: spec.clone(),
                }),
                None => g.external.push((
                    f.rel_path.clone(),
                    spec.strip_prefix("mod:").unwrap_or(spec).to_string(),
                )),
            }
        }
    }
    g.cycles = find_cycles(files, &g.internal);

    let pg = crate::analysis::packages::compute(files, &g.internal);
    g.intra_edges = pg.intra_edges;
    g.inter_edges = pg.inter_edges;
    g.packages = pg.packages;
    g.package_matrix = pg.package_matrix;
    g.package_cycles = pg.package_cycles;
    g
}

/// Strongly connected components (Kosaraju, iterative) with size > 1,
/// plus self-loops. Each component is sorted; components are ordered
/// by size descending then first element.
fn find_cycles(files: &[FileStat], edges: &[ResolvedEdge]) -> Vec<Vec<String>> {
    let nodes: Vec<String> = files.iter().map(|f| f.rel_path.clone()).collect();
    find_cycles_in(&nodes, edges)
}

pub(crate) fn find_cycles_in(nodes: &[String], edges: &[ResolvedEdge]) -> Vec<Vec<String>> {
    let mut adj: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut radj: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut self_loops: HashSet<&str> = HashSet::new();
    for node in nodes {
        adj.entry(node.as_str()).or_default();
        radj.entry(node.as_str()).or_default();
    }
    let mut seen_pairs: HashSet<(&str, &str)> = HashSet::new();
    for e in edges {
        if !seen_pairs.insert((e.from.as_str(), e.to.as_str())) {
            continue;
        }
        if e.from == e.to {
            self_loops.insert(e.from.as_str());
        }
        adj.entry(e.from.as_str()).or_default().push(e.to.as_str());
        radj.entry(e.to.as_str()).or_default().push(e.from.as_str());
    }

    let mut visited: HashSet<&str> = HashSet::new();
    let mut order: Vec<&str> = Vec::new();
    for start in adj.keys() {
        if visited.contains(start) {
            continue;
        }
        let mut stack: Vec<(&str, usize)> = vec![(start, 0)];
        visited.insert(start);
        while let Some(&(node, idx)) = stack.last() {
            let neighbors = adj.get(node).map(|v| v.as_slice()).unwrap_or(&[]);
            if idx < neighbors.len() {
                stack.last_mut().unwrap().1 += 1;
                let next = neighbors[idx];
                if visited.insert(next) {
                    stack.push((next, 0));
                }
            } else {
                order.push(node);
                stack.pop();
            }
        }
    }

    let mut assigned: HashSet<&str> = HashSet::new();
    let mut cycles: Vec<Vec<String>> = Vec::new();
    for &start in order.iter().rev() {
        if assigned.contains(start) {
            continue;
        }
        let mut comp: Vec<&str> = Vec::new();
        let mut stack = vec![start];
        assigned.insert(start);
        while let Some(node) = stack.pop() {
            comp.push(node);
            if let Some(preds) = radj.get(node) {
                for &p in preds {
                    if assigned.insert(p) {
                        stack.push(p);
                    }
                }
            }
        }
        let is_cycle = comp.len() > 1 || comp.iter().any(|n| self_loops.contains(n));
        if is_cycle {
            let mut names: Vec<String> = comp.iter().map(|s| s.to_string()).collect();
            names.sort();
            cycles.push(names);
        }
    }
    cycles.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a[0].cmp(&b[0])));
    cycles
}
