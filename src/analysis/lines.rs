//! Per-file text analysis: line classification, markers, EOL/indent
//! hygiene and approximate function spans.

use crate::collect::{LONG_LINE_LIMIT, MARKERS};
use crate::languages::{fn_keywords, is_c_style, LangDef};

/// One detected function: name, 1-based start line, and span in lines
/// (start of this function to just before the next — trailing blank
/// lines excluded). Heuristic; see `function_name`.
#[derive(Debug, Clone, PartialEq)]
pub struct FnSpan {
    pub name: String,
    pub start_line: u32,
    pub len_lines: u32,
    /// Approximate cyclomatic complexity (1 + branch tokens on code
    /// lines of the span); see `branch_count`.
    pub complexity: u32,
    /// A comment/doc line immediately precedes the declaration (or a
    /// docstring follows it).
    pub has_doc: bool,
    /// Declaration looks exported/public (`pub fn`, `export`,
    /// non-underscore top-level `def`, capitalized Go name, `public`).
    pub is_public: bool,
}

#[derive(Debug, Default)]
pub struct TextStats {
    pub lines: u32,
    pub code: u32,
    pub blank: u32,
    pub comment: u32,
    pub markers: [u32; 4],
    pub long_lines: u32,
    pub max_line_len: usize,
    pub crlf_lines: u32,
    pub lf_lines: u32,
    pub tab_lines: u32,
    pub space_lines: u32,
    pub asserts: u32,
    pub has_license: bool,
    pub is_generated: bool,
    pub is_minified: bool,
    pub has_bom: bool,
    pub functions: Vec<FnSpan>,
}

pub(crate) fn contains_ascii_ci(haystack: &str, needle: &str) -> bool {
    let n = needle.len();
    if n == 0 || haystack.len() < n {
        return n == 0;
    }
    haystack
        .as_bytes()
        .windows(n)
        .any(|w| w.eq_ignore_ascii_case(needle.as_bytes()))
}

pub fn analyze_text(content: &str, lang: LangDef) -> TextStats {
    let mut st = TextStats::default();
    let rows: Vec<&str> = content.lines().collect();
    let mut in_block = false;

    for raw in &rows {
        st.lines += 1;
        let line_len = raw.chars().count();
        st.max_line_len = st.max_line_len.max(line_len);
        if line_len > LONG_LINE_LIMIT {
            st.long_lines += 1;
        }
        for (i, m) in MARKERS.iter().enumerate() {
            if contains_ascii_ci(raw, m) {
                st.markers[i] += 1;
            }
        }

        let t = raw.trim();
        if !t.is_empty() {
            if raw.starts_with('\t') {
                st.tab_lines += 1;
            } else if raw.starts_with(' ') {
                st.space_lines += 1;
            }
        }
        if t.is_empty() && !in_block {
            st.blank += 1;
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
                        st.comment += 1;
                    } else {
                        st.code += 1;
                    }
                }
                None => st.comment += 1,
            }
            continue;
        }
        if lang.line_comments.iter().any(|c| t.starts_with(c)) {
            st.comment += 1;
            continue;
        }
        if let Some((start, end)) = lang.block_comment {
            if let Some(pos) = t.find(start) {
                // Block comment opens before any code on this line.
                if t[..pos].trim().is_empty() {
                    if !t[pos + start.len()..].contains(end) {
                        in_block = true;
                    }
                    st.comment += 1;
                    continue;
                }
            }
        }
        st.code += 1;
    }

    let total_nl = content.matches('\n').count() as u32;
    st.crlf_lines = content.matches("\r\n").count() as u32;
    st.lf_lines = total_nl - st.crlf_lines;
    st.functions = find_functions(&rows, lang);

    let flags = code_line_flags(&rows, lang);
    st.asserts = rows
        .iter()
        .zip(&flags)
        .filter(|(_, is_code)| **is_code)
        .filter(|(raw, _)| {
            let l = raw.to_ascii_lowercase();
            l.contains("assert") || l.contains("expect(")
        })
        .count() as u32;
    st.has_license = has_license_header(&rows);
    st.is_generated = is_generated_header(&rows);
    st.has_bom = content.starts_with('\u{FEFF}');
    let total_chars: usize = rows.iter().map(|r| r.chars().count()).sum();
    let avg_len = if rows.is_empty() {
        0
    } else {
        total_chars / rows.len()
    };
    st.is_minified = st.code >= 3 && st.max_line_len >= 500 && avg_len >= 200;
    st
}

fn is_ident(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

pub(crate) fn find_word(haystack: &str, word: &str) -> Option<usize> {
    haystack.match_indices(word).find_map(|(i, _)| {
        let before_ok = haystack[..i].chars().last().is_none_or(|c| !is_ident(c));
        let after_ok = haystack[i + word.len()..]
            .chars()
            .next()
            .is_none_or(|c| !is_ident(c));
        (before_ok && after_ok).then_some(i)
    })
}

fn take_ident(s: &str) -> Option<(&str, &str)> {
    let name: String = s.chars().take_while(|&c| is_ident(c)).collect();
    match name.chars().next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {
            Some((&s[..name.len()], &s[name.len()..]))
        }
        _ => None,
    }
}

const CONTROL_WORDS: [&str; 9] = [
    "if", "for", "while", "switch", "catch", "return", "with", "else", "do",
];

fn last_meaningful_token(s: &str) -> Option<&str> {
    s.split_whitespace()
        .rev()
        .find(|t| !matches!(*t, "const" | "let" | "var" | "export" | "async"))
}

/// Approximate function detection: a keyword-led declaration (`fn`,
/// `func`, `def`, `function`, `fun`, ...), a Go receiver method, an
/// arrow-function assignment, a shell `name() {`, or — for C-style
/// languages — `<type> <name>(...) {`. Returns the function name.
pub fn function_name(raw: &str, lang: LangDef) -> Option<String> {
    let t = raw.trim();
    if t.is_empty()
        || lang.line_comments.iter().any(|c| t.starts_with(c))
        || lang
            .block_comment
            .is_some_and(|(start, _)| t.starts_with(start))
    {
        return None;
    }

    for kw in fn_keywords(lang.name) {
        let Some(pos) = find_word(t, kw) else {
            continue;
        };
        let rest = t[pos + kw.len()..].trim_start();
        if let Some(rest) = rest.strip_prefix('(') {
            // Receiver method: func (r *T) Name(
            if let Some(close) = rest.find(')') {
                if let Some((name, after)) = take_ident(rest[close + 1..].trim_start()) {
                    if after.contains('(') {
                        return Some(name.to_string());
                    }
                }
            }
            // Anonymous: const f = function (
            if let Some(eq) = t[..pos].rfind('=') {
                if let Some(name) = last_meaningful_token(&t[..eq]) {
                    if name.chars().all(is_ident) {
                        return Some(name.to_string());
                    }
                }
            }
            continue;
        }
        if let Some((name, after)) = take_ident(rest) {
            if let Some(p) = after.find('(') {
                if !after[..p].contains([';', '{', '=']) {
                    return Some(name.to_string());
                }
            }
            if lang.name == "Ruby" && after.trim().is_empty() {
                return Some(name.to_string());
            }
        }
    }

    // Arrow assignment: const f = (x) => ... / const f = async () => ...
    if let Some(ap) = t.find("=>") {
        if let Some(eq) = t[..ap].rfind('=') {
            if let Some(name) = last_meaningful_token(&t[..eq]) {
                let name = name.trim_end_matches(':');
                if take_ident(name).is_some_and(|(n, rest)| n == name && rest.is_empty()) {
                    return Some(name.to_string());
                }
            }
        }
    }

    if lang.name == "Shell" {
        if let Some((name, after)) = take_ident(t) {
            if after.starts_with("()") {
                return Some(name.to_string());
            }
        }
    }

    if is_c_style(lang.name) {
        let first = t.split_whitespace().next().unwrap_or("");
        if CONTROL_WORDS.contains(&first) || t.ends_with(';') || t.contains('=') {
            return None;
        }
        let paren = t.find('(')?;
        let after_close = t[t.rfind(')')? + 1..].trim();
        if !(after_close.is_empty() || after_close == "{" || after_close.starts_with("throws")) {
            return None;
        }
        let tokens: Vec<&str> = t[..paren]
            .split(|c: char| !(is_ident(c) || c == ':'))
            .filter(|s| !s.is_empty())
            .collect();
        if tokens.len() < 2 {
            return None;
        }
        let name = tokens[tokens.len() - 1];
        let prev = tokens[tokens.len() - 2];
        if CONTROL_WORDS.contains(&prev) || CONTROL_WORDS.contains(&name) {
            return None;
        }
        if take_ident(name).is_some_and(|(n, rest)| n == name && rest.is_empty()) {
            return Some(name.to_string());
        }
    }
    None
}

pub fn find_functions(rows: &[&str], lang: LangDef) -> Vec<FnSpan> {
    let flags = code_line_flags(rows, lang);
    let mut starts: Vec<(usize, String)> = Vec::new();
    for (i, raw) in rows.iter().enumerate() {
        if let Some(name) = function_name(raw, lang) {
            starts.push((i, name));
        }
    }
    starts
        .iter()
        .enumerate()
        .map(|(k, (idx, name))| {
            let mut end = starts.get(k + 1).map(|(n, _)| *n).unwrap_or(rows.len());
            while end > *idx + 1 && rows[end - 1].trim().is_empty() {
                end -= 1;
            }
            let branches: u32 = rows[*idx..end]
                .iter()
                .zip(&flags[*idx..end])
                .filter(|(_, is_code)| **is_code)
                .map(|(raw, _)| branch_count(raw))
                .sum();
            FnSpan {
                name: name.clone(),
                start_line: (*idx + 1) as u32,
                len_lines: (end - idx).max(1) as u32,
                complexity: 1 + branches,
                has_doc: has_doc_comment(rows, *idx, lang),
                is_public: is_public_decl(rows[*idx], name, lang),
            }
        })
        .collect()
}

/// Per-line code/comment classification mirroring `normalized_lines`.
fn code_line_flags(rows: &[&str], lang: LangDef) -> Vec<bool> {
    let mut out = Vec::with_capacity(rows.len());
    let mut in_block = false;
    for raw in rows {
        let t = raw.trim();
        if t.is_empty() && !in_block {
            out.push(false);
            continue;
        }
        if in_block {
            match lang.block_comment.and_then(|(_, end)| t.rfind(end)) {
                Some(pos) => {
                    in_block = false;
                    let suffix = t[pos + lang.block_comment.unwrap().1.len()..].trim();
                    out.push(
                        !suffix.is_empty()
                            && !lang.line_comments.iter().any(|c| suffix.starts_with(c)),
                    );
                }
                None => out.push(false),
            }
            continue;
        }
        if lang.line_comments.iter().any(|c| t.starts_with(c)) {
            out.push(false);
            continue;
        }
        if let Some((start, end)) = lang.block_comment {
            if let Some(pos) = t.find(start) {
                if t[..pos].trim().is_empty() {
                    if let Some(epos) = t[pos + start.len()..].find(end) {
                        let suffix = t[pos + start.len() + epos + end.len()..].trim();
                        out.push(!suffix.is_empty());
                    } else {
                        in_block = true;
                        out.push(false);
                    }
                    continue;
                }
            }
        }
        out.push(true);
    }
    out
}

/// Branch tokens on one code line: `if/for/while/case/catch`, `&&`,
/// `||`, match arms `=>`, and ternary/try `?` (optional chaining `?.`
/// excluded). Strings are not parsed out — heuristic by design.
fn branch_count(line: &str) -> u32 {
    let mut n: u32 = line
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|tok| matches!(*tok, "if" | "for" | "while" | "case" | "catch"))
        .count() as u32;
    n += line.matches("&&").count() as u32;
    n += line.matches("||").count() as u32;
    n += line.matches("=>").count() as u32;
    let chars: Vec<char> = line.chars().collect();
    for i in 0..chars.len() {
        if chars[i] == '?' && (i == 0 || chars[i - 1] != '?') && chars.get(i + 1) != Some(&'.') {
            n += 1;
        }
    }
    n
}

fn is_comment_text(t: &str, lang: LangDef) -> bool {
    lang.line_comments.iter().any(|c| t.starts_with(c))
        || lang
            .block_comment
            .map(|(start, _)| t.starts_with(start))
            .unwrap_or(false)
        || t.starts_with('*')
}

fn has_doc_comment(rows: &[&str], idx: usize, lang: LangDef) -> bool {
    if let Some(next) = rows.get(idx + 1) {
        let t = next.trim();
        if t.starts_with("\"\"\"") || t.starts_with("'''") {
            return true;
        }
    }
    let mut j = idx;
    while j > 0 {
        j -= 1;
        if idx - j > 6 {
            break;
        }
        let t = rows[j].trim();
        if t.is_empty() {
            continue;
        }
        if t.starts_with("#[") || t.starts_with('@') {
            continue;
        }
        return is_comment_text(t, lang);
    }
    false
}

fn is_public_decl(raw: &str, name: &str, lang: LangDef) -> bool {
    let t = raw.trim();
    match lang.name {
        "Rust" => t.starts_with("pub "),
        "JavaScript" | "TypeScript" => t.starts_with("export "),
        "Python" => !raw.starts_with(|c: char| c.is_whitespace()) && !name.starts_with('_'),
        "Go" => name
            .chars()
            .next()
            .map(|c| c.is_ascii_uppercase())
            .unwrap_or(false),
        "Java" | "C#" => t
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .any(|w| w == "public"),
        _ => false,
    }
}

fn has_license_header(rows: &[&str]) -> bool {
    let mut seen = 0usize;
    for raw in rows {
        let t = raw.trim();
        if t.is_empty() {
            continue;
        }
        seen += 1;
        if seen > 8 {
            break;
        }
        let l = t.to_ascii_lowercase();
        if l.contains("copyright")
            || l.contains("license")
            || l.contains("licence")
            || l.contains("spdx")
            || l.contains("all rights reserved")
        {
            return true;
        }
    }
    false
}

fn is_generated_header(rows: &[&str]) -> bool {
    let mut seen = 0usize;
    for raw in rows {
        let t = raw.trim();
        if t.is_empty() {
            continue;
        }
        seen += 1;
        if seen > 5 {
            break;
        }
        let l = t.to_ascii_lowercase();
        if l.contains("@generated")
            || l.contains("generated by")
            || l.contains("auto-generated")
            || l.contains("autogenerated")
            || l.contains("do not edit")
            || l.contains("code generated")
        {
            return true;
        }
    }
    false
}

/// Lines usable for clone comparison: blank and comment lines dropped
/// (block-comment state tracked like `analyze_text`), remaining code
/// whitespace-collapsed so reindented copies still match.
pub fn normalized_lines(content: &str, lang: LangDef) -> Vec<String> {
    let collapse = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = Vec::new();
    let mut in_block = false;
    for raw in content.lines() {
        let t = raw.trim();
        if t.is_empty() && !in_block {
            continue;
        }
        if in_block {
            match lang.block_comment.and_then(|(_, end)| t.rfind(end)) {
                Some(pos) => {
                    in_block = false;
                    let suffix = t[pos + lang.block_comment.unwrap().1.len()..].trim();
                    if !suffix.is_empty()
                        && !lang.line_comments.iter().any(|c| suffix.starts_with(c))
                    {
                        out.push(collapse(suffix));
                    }
                }
                None => continue,
            }
            continue;
        }
        if lang.line_comments.iter().any(|c| t.starts_with(c)) {
            continue;
        }
        if let Some((start, end)) = lang.block_comment {
            if let Some(pos) = t.find(start) {
                if t[..pos].trim().is_empty() {
                    if let Some(epos) = t[pos + start.len()..].find(end) {
                        let suffix = t[pos + start.len() + epos + end.len()..].trim();
                        if !suffix.is_empty() {
                            out.push(collapse(suffix));
                        }
                    } else {
                        in_block = true;
                    }
                    continue;
                }
            }
        }
        out.push(collapse(t));
    }
    out
}

const TYPE2_KEYWORDS: [&str; 44] = [
    "if",
    "else",
    "for",
    "while",
    "do",
    "switch",
    "case",
    "break",
    "continue",
    "return",
    "fn",
    "func",
    "function",
    "def",
    "class",
    "struct",
    "enum",
    "impl",
    "trait",
    "pub",
    "use",
    "import",
    "from",
    "export",
    "const",
    "let",
    "var",
    "new",
    "try",
    "catch",
    "throw",
    "throws",
    "public",
    "private",
    "protected",
    "static",
    "in",
    "go",
    "defer",
    "range",
    "match",
    "type",
    "interface",
    "package",
];

fn type2_line(line: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    let mut out = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c == '"' || c == '`' {
            i += 1;
            while i < chars.len() {
                if chars[i] == '\\' {
                    i += 2;
                    continue;
                }
                if chars[i] == c {
                    i += 1;
                    break;
                }
                i += 1;
            }
            out.push_str("STR ");
        } else if c == '\'' {
            // Char literal ('x') vs lifetime ('a): only a short literal
            // closed by a quote not followed by an identifier char counts.
            let mut j = i + 1;
            let mut content_len = 0usize;
            while j < chars.len() && chars[j] != '\'' && content_len <= 2 {
                if chars[j] == '\\' {
                    j += 1;
                }
                j += 1;
                content_len += 1;
            }
            if j < chars.len()
                && chars[j] == '\''
                && content_len <= 2
                && !chars.get(j + 1).map(|n| is_ident(*n)).unwrap_or(false)
            {
                out.push_str("STR ");
                i = j + 1;
            } else {
                out.push(c);
                i += 1;
            }
        } else if c.is_ascii_digit() {
            while i < chars.len()
                && (chars[i].is_ascii_alphanumeric() || matches!(chars[i], '.' | '_'))
            {
                i += 1;
            }
            out.push_str("NUM ");
        } else if c.is_ascii_alphabetic() || c == '_' || c == '$' {
            let start = i;
            while i < chars.len() && (is_ident(chars[i]) || chars[i] == '$') {
                i += 1;
            }
            let ident: String = chars[start..i].iter().collect();
            if TYPE2_KEYWORDS.contains(&ident.as_str()) {
                out.push_str(&ident);
            } else {
                out.push_str("ID");
            }
            out.push(' ');
        } else {
            out.push(c);
            i += 1;
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Type-2 clone lines: like `normalized_lines`, but identifiers become
/// `ID`, literals `STR`, numbers `NUM` (keywords kept), so copies with
/// renamed variables/literals still match.
pub fn normalized_lines_type2(content: &str, lang: LangDef) -> Vec<String> {
    normalized_lines(content, lang)
        .iter()
        .map(|l| type2_line(l))
        .collect()
}
