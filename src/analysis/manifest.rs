//! Dependency inventory: best-effort parsing of the manifest files a
//! scan already reads (Cargo.toml, package.json, go.mod,
//! requirements.txt, pyproject.toml). Versions are not recorded — only
//! ecosystem, package name and dependency kind.

use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dep {
    pub ecosystem: String,
    pub name: String,
    /// dependencies | dev-dependencies | build-dependencies |
    /// peer-dependencies | optional-dependencies | require | install
    pub kind: String,
}

pub fn parse_manifest(path: &Path, content: &str) -> Vec<Dep> {
    let file = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match file.as_str() {
        "cargo.toml" => parse_cargo_toml(content),
        "package.json" => parse_package_json(content),
        "go.mod" => parse_go_mod(content),
        "requirements.txt" => parse_requirements(content),
        "pyproject.toml" => parse_pyproject(content),
        _ => Vec::new(),
    }
}

/// The package's own name/module as declared by a manifest found in
/// the tree (Cargo `[package].name`, npm `"name"`, Go `module`,
/// pyproject `[project].name`). Used to skip self-imports when
/// cross-checking declared vs imported dependencies.
pub fn own_package_name(path: &Path, content: &str) -> Option<String> {
    let file = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match file.as_str() {
        "cargo.toml" | "pyproject.toml" => {
            let section = if file == "cargo.toml" {
                "[package]"
            } else {
                "[project]"
            };
            let mut in_section = false;
            for line in content.lines() {
                let t = line.trim();
                if t.starts_with('[') {
                    in_section = t == section;
                } else if in_section {
                    if let Some(rest) = t.strip_prefix("name") {
                        if let Some(eq) = rest.find('=') {
                            let name = clean_key(&rest[eq + 1..]);
                            if !name.is_empty() {
                                return Some(name);
                            }
                        }
                    }
                }
            }
            None
        }
        "package.json" => {
            let pos = content.find("\"name\"")?;
            let rest = &content[pos + 6..];
            let colon = rest.find(':')?;
            let after = rest[colon + 1..].trim_start();
            let quoted = after.strip_prefix('"')?;
            let end = quoted.find('"')?;
            let name = &quoted[..end];
            if name.is_empty() {
                None
            } else {
                Some(name.to_string())
            }
        }
        "go.mod" => content.lines().find_map(|line| {
            line.trim()
                .strip_prefix("module ")
                .map(|m| m.split_whitespace().next().unwrap_or("").to_string())
                .filter(|m| !m.is_empty())
        }),
        _ => None,
    }
}

fn dep(ecosystem: &str, name: &str, kind: &str) -> Option<Dep> {
    let name = name.trim().trim_matches('"').trim_matches('\'');
    if name.is_empty() || name.starts_with('-') {
        None
    } else {
        Some(Dep {
            ecosystem: ecosystem.to_string(),
            name: name.to_string(),
            kind: kind.to_string(),
        })
    }
}

fn clean_key(s: &str) -> String {
    s.trim()
        .trim_matches('"')
        .trim_matches('\'')
        .trim_end_matches(',')
        .to_string()
}

/// Extract the dependency kind from a TOML table path such as
/// `dependencies`, `dev-dependencies`, `target.'cfg(x)'.dependencies`.
fn toml_kind(section: &str) -> Option<&'static str> {
    if section == "dependencies" || section.ends_with(".dependencies") {
        Some("dependencies")
    } else if section.contains("dev-dependencies") {
        Some("dev-dependencies")
    } else if section.contains("build-dependencies") {
        Some("build-dependencies")
    } else if section == "workspace.dependencies" {
        Some("dependencies")
    } else {
        None
    }
}

/// `[dependencies.foo]` style subtable: dependency name is the segment
/// right after `dependencies`.
fn toml_subtable_dep(section: &str) -> Option<(&'static str, String)> {
    for marker in ["dependencies.", "dev-dependencies.", "build-dependencies."] {
        if let Some(pos) = section.find(marker) {
            let kind = toml_kind(&section[..pos + marker.len() - 1])?;
            let name = clean_key(&section[pos + marker.len()..]);
            return Some((kind, name));
        }
    }
    None
}

fn parse_cargo_toml(content: &str) -> Vec<Dep> {
    let mut out = Vec::new();
    let mut section = String::new();
    for raw in content.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.starts_with('[') && line.ends_with(']') {
            section = line
                .trim_matches(|c| c == '[' || c == ']')
                .trim()
                .trim_matches('"')
                .to_string();
            if let Some((kind, name)) = toml_subtable_dep(&section) {
                if let Some(d) = dep("cargo", &name, kind) {
                    out.push(d);
                }
            }
            continue;
        }
        let Some(kind) = toml_kind(&section) else {
            continue;
        };
        if toml_subtable_dep(&section).is_some() {
            continue; // inside [dependencies.foo]: keys are version/features
        }
        if let Some(eq) = line.find('=') {
            if let Some(d) = dep("cargo", &clean_key(&line[..eq]), kind) {
                out.push(d);
            }
        }
    }
    out
}

struct JsonScanner<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonScanner<'a> {
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }
    /// Read a JSON string starting at the current `"`.
    fn read_string(&mut self) -> Option<String> {
        if self.peek()? != b'"' {
            return None;
        }
        self.pos += 1;
        let mut s = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            self.pos += 1;
            match b {
                b'"' => return Some(s),
                b'\\' => {
                    if self.pos < self.bytes.len() {
                        let e = self.bytes[self.pos] as char;
                        self.pos += 1;
                        s.push(match e {
                            'n' => '\n',
                            't' => '\t',
                            _ => e,
                        });
                    }
                }
                _ => {
                    // Push one full UTF-8 char.
                    let start = self.pos - 1;
                    let ch_len = utf8_len(b);
                    let end = (start + ch_len).min(self.bytes.len());
                    if let Ok(s2) = std::str::from_utf8(&self.bytes[start..end]) {
                        s.push_str(s2);
                    }
                    self.pos = end;
                }
            }
        }
        None
    }
    fn skip_value(&mut self) {
        self.skip_ws();
        match self.peek() {
            Some(b'{') | Some(b'[') => {
                let mut depth = 0i32;
                while self.pos < self.bytes.len() {
                    match self.bytes[self.pos] {
                        b'"' => {
                            let _ = self.read_string();
                            continue;
                        }
                        b'{' | b'[' => depth += 1,
                        b'}' | b']' => {
                            depth -= 1;
                            self.pos += 1;
                            if depth == 0 {
                                return;
                            }
                            continue;
                        }
                        _ => {}
                    }
                    self.pos += 1;
                }
            }
            Some(_) => {
                while self.pos < self.bytes.len()
                    && !matches!(self.bytes[self.pos], b',' | b'}' | b']')
                {
                    self.pos += 1;
                }
            }
            None => {}
        }
    }
}

fn utf8_len(first: u8) -> usize {
    if first < 0x80 {
        1
    } else if first >= 0xF0 {
        4
    } else if first >= 0xE0 {
        3
    } else {
        2
    }
}

fn parse_package_json(content: &str) -> Vec<Dep> {
    const KINDS: [(&str, &str); 4] = [
        ("dependencies", "dependencies"),
        ("devDependencies", "dev-dependencies"),
        ("peerDependencies", "peer-dependencies"),
        ("optionalDependencies", "optional-dependencies"),
    ];
    let mut sc = JsonScanner {
        bytes: content.as_bytes(),
        pos: 0,
    };
    let mut out = Vec::new();
    sc.skip_ws();
    if sc.peek() != Some(b'{') {
        return out;
    }
    sc.pos += 1;
    loop {
        sc.skip_ws();
        match sc.peek() {
            Some(b'}') | None => break,
            Some(b',') => {
                sc.pos += 1;
            }
            Some(b'"') => {
                let Some(key) = sc.read_string() else { break };
                sc.skip_ws();
                if sc.peek() == Some(b':') {
                    sc.pos += 1;
                }
                sc.skip_ws();
                let kind = KINDS.iter().find(|(k, _)| *k == key).map(|(_, v)| *v);
                if let (Some(kind), Some(b'{')) = (kind, sc.peek()) {
                    sc.pos += 1;
                    collect_json_keys(&mut sc, "npm", kind, &mut out);
                } else {
                    sc.skip_value();
                }
            }
            Some(_) => sc.pos += 1,
        }
    }
    out
}

fn collect_json_keys(sc: &mut JsonScanner, ecosystem: &str, kind: &str, out: &mut Vec<Dep>) {
    loop {
        sc.skip_ws();
        match sc.peek() {
            Some(b'}') => {
                sc.pos += 1;
                return;
            }
            Some(b',') => sc.pos += 1,
            Some(b'"') => {
                let Some(key) = sc.read_string() else { return };
                sc.skip_ws();
                if sc.peek() == Some(b':') {
                    sc.pos += 1;
                }
                if let Some(d) = dep(ecosystem, &key, kind) {
                    out.push(d);
                }
                sc.skip_value();
            }
            Some(_) => sc.pos += 1,
            None => return,
        }
    }
}

fn parse_go_mod(content: &str) -> Vec<Dep> {
    let mut out = Vec::new();
    let mut in_block = false;
    for raw in content.lines() {
        let line = raw.split("//").next().unwrap_or("").trim();
        if in_block {
            if line == ")" {
                in_block = false;
            } else if let Some(first) = line.split_whitespace().next() {
                if let Some(d) = dep("go", first, "require") {
                    out.push(d);
                }
            }
            continue;
        }
        if line == "require (" {
            in_block = true;
        } else if let Some(rest) = line.strip_prefix("require ") {
            if let Some(first) = rest.split_whitespace().next() {
                if let Some(d) = dep("go", first, "require") {
                    out.push(d);
                }
            }
        }
    }
    out
}

fn pip_name(s: &str) -> String {
    let end = s
        .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')))
        .unwrap_or(s.len());
    s[..end].to_string()
}

fn parse_requirements(content: &str) -> Vec<Dep> {
    let mut out = Vec::new();
    for raw in content.lines() {
        let line = raw.split(" #").next().unwrap_or("").trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('-') {
            continue;
        }
        if let Some(d) = dep("pip", &pip_name(line), "install") {
            out.push(d);
        }
    }
    out
}

fn parse_pyproject(content: &str) -> Vec<Dep> {
    let mut out = Vec::new();
    let mut section = String::new();
    let mut in_project_deps = false;
    for raw in content.lines() {
        let line = raw.trim();
        if line.starts_with('[') && line.ends_with(']') {
            section = line
                .trim_matches(|c| c == '[' || c == ']')
                .trim()
                .to_string();
            in_project_deps = false;
            if section == "tool.poetry.dependencies" {
                continue;
            }
            continue;
        }
        if section == "tool.poetry.dependencies" {
            if let Some(eq) = line.find('=') {
                let key = clean_key(line[..eq].split('#').next().unwrap_or(""));
                if key != "python" {
                    if let Some(d) = dep("pip", &key, "install") {
                        out.push(d);
                    }
                }
            }
            continue;
        }
        if section == "project" && line.starts_with("dependencies") && line.contains('=') {
            in_project_deps = true;
            collect_quoted_names(raw, &mut out);
            if line.contains(']') {
                in_project_deps = false;
            }
            continue;
        }
        if in_project_deps {
            collect_quoted_names(raw, &mut out);
            if line.contains(']') {
                in_project_deps = false;
            }
        }
    }
    out
}

fn collect_quoted_names(s: &str, out: &mut Vec<Dep>) {
    let mut rest = s;
    while let Some(q) = rest.find(['"', '\'']) {
        // Only double-quoted TOML strings are common here; accept both.
        let quote = rest.as_bytes()[q] as char;
        let after = &rest[q + 1..];
        if let Some(end) = after.find(quote) {
            if let Some(d) = dep("pip", &pip_name(&after[..end]), "install") {
                out.push(d);
            }
            rest = &after[end + 1..];
        } else {
            break;
        }
    }
}
