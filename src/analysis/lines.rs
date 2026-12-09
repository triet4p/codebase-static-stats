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
            FnSpan {
                name: name.clone(),
                start_line: (*idx + 1) as u32,
                len_lines: (end - idx).max(1) as u32,
            }
        })
        .collect()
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
