//! Baseline diff: parse a previous JSON report (our own format, via a
//! small hand-written JSON parser — no serde dependency), snapshot the
//! current scan into the same shape, and diff headline metrics.
//! Also evaluates `--fail-on` rules against the current snapshot/diff.

use crate::analysis::aggregate::{by_language, function_stats, git_hotspots, totals};
use crate::analysis::clones::clone_pairs;
use crate::analysis::imports::build_graph;
use crate::collect::{ScanReport, MARKERS};
use std::collections::BTreeMap;
use std::path::Path;

// ---------- minimal JSON parser (for our own report format) ----------

#[derive(Debug, Clone)]
pub enum JsonValue {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<JsonValue>),
    Obj(Vec<(String, JsonValue)>),
}

impl JsonValue {
    pub fn get(&self, key: &str) -> Option<&JsonValue> {
        match self {
            JsonValue::Obj(pairs) => pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn as_u64(&self) -> Option<u64> {
        match self {
            JsonValue::Num(n) if *n >= 0.0 => Some(*n as u64),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            JsonValue::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn as_arr(&self) -> Option<&Vec<JsonValue>> {
        match self {
            JsonValue::Arr(v) => Some(v),
            _ => None,
        }
    }
}

struct JsonParser {
    chars: Vec<char>,
    pos: usize,
}

impl JsonParser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }
    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += 1;
        Some(c)
    }
    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(c) if c.is_whitespace()) {
            self.pos += 1;
        }
    }
    fn expect(&mut self, want: char) -> Result<(), String> {
        self.skip_ws();
        if self.bump() == Some(want) {
            Ok(())
        } else {
            Err(format!(
                "JSON parse error at offset {}: expected '{want}'",
                self.pos
            ))
        }
    }
    fn parse_string(&mut self) -> Result<String, String> {
        self.expect('"')?;
        let mut out = String::new();
        loop {
            let Some(c) = self.bump() else {
                return Err("JSON parse error: unterminated string".to_string());
            };
            match c {
                '"' => return Ok(out),
                '\\' => {
                    let Some(e) = self.bump() else {
                        return Err("JSON parse error: unterminated escape".to_string());
                    };
                    match e {
                        'n' => out.push('\n'),
                        't' => out.push('\t'),
                        'r' => out.push('\r'),
                        'b' => out.push('\u{8}'),
                        'f' => out.push('\u{c}'),
                        '/' => out.push('/'),
                        '\\' => out.push('\\'),
                        '"' => out.push('"'),
                        'u' => {
                            let hex: String = (0..4).filter_map(|_| self.bump()).collect();
                            let code = u32::from_str_radix(&hex, 16)
                                .map_err(|_| "JSON parse error: bad \\u escape".to_string())?;
                            if (0xD800..0xDC00).contains(&code) {
                                // High surrogate: consume a following \uXXXX low part.
                                let save = self.pos;
                                if self.bump() == Some('\\') && self.bump() == Some('u') {
                                    let hex2: String = (0..4).filter_map(|_| self.bump()).collect();
                                    if let Ok(lo) = u32::from_str_radix(&hex2, 16) {
                                        if (0xDC00..0xE000).contains(&lo) {
                                            let combined =
                                                0x10000 + (((code - 0xD800) << 10) | (lo - 0xDC00));
                                            out.push(
                                                char::from_u32(combined).unwrap_or('\u{FFFD}'),
                                            );
                                            continue;
                                        }
                                    }
                                }
                                self.pos = save;
                                out.push('\u{FFFD}');
                            } else {
                                out.push(char::from_u32(code).unwrap_or('\u{FFFD}'));
                            }
                        }
                        other => {
                            return Err(format!(
                                "JSON parse error at offset {}: bad escape \\{other}",
                                self.pos
                            ))
                        }
                    }
                }
                _ => out.push(c),
            }
        }
    }
    fn parse_number(&mut self) -> Result<JsonValue, String> {
        let start = self.pos;
        while matches!(self.peek(), Some(c) if c.is_ascii_digit() || matches!(c, '-'|'+'|'.'|'e'|'E'))
        {
            self.pos += 1;
        }
        let text: String = self.chars[start..self.pos].iter().collect();
        text.trim()
            .parse::<f64>()
            .map(JsonValue::Num)
            .map_err(|_| format!("JSON parse error at offset {start}: bad number"))
    }
    fn parse_value(&mut self) -> Result<JsonValue, String> {
        self.skip_ws();
        match self.peek() {
            Some('{') => {
                self.bump();
                let mut pairs = Vec::new();
                self.skip_ws();
                if self.peek() == Some('}') {
                    self.bump();
                    return Ok(JsonValue::Obj(pairs));
                }
                loop {
                    self.skip_ws();
                    let key = self.parse_string()?;
                    self.expect(':')?;
                    let val = self.parse_value()?;
                    pairs.push((key, val));
                    self.skip_ws();
                    match self.bump() {
                        Some(',') => continue,
                        Some('}') => return Ok(JsonValue::Obj(pairs)),
                        _ => {
                            return Err(format!(
                                "JSON parse error at offset {}: expected ',' or '}}'",
                                self.pos
                            ))
                        }
                    }
                }
            }
            Some('[') => {
                self.bump();
                let mut items = Vec::new();
                self.skip_ws();
                if self.peek() == Some(']') {
                    self.bump();
                    return Ok(JsonValue::Arr(items));
                }
                loop {
                    items.push(self.parse_value()?);
                    self.skip_ws();
                    match self.bump() {
                        Some(',') => continue,
                        Some(']') => return Ok(JsonValue::Arr(items)),
                        _ => {
                            return Err(format!(
                                "JSON parse error at offset {}: expected ',' or ']'",
                                self.pos
                            ))
                        }
                    }
                }
            }
            Some('"') => Ok(JsonValue::Str(self.parse_string()?)),
            Some('t') => self.parse_lit("true", JsonValue::Bool(true)),
            Some('f') => self.parse_lit("false", JsonValue::Bool(false)),
            Some('n') => self.parse_lit("null", JsonValue::Null),
            Some(c) if c.is_ascii_digit() || c == '-' => self.parse_number(),
            _ => Err(format!(
                "JSON parse error at offset {}: unexpected character",
                self.pos
            )),
        }
    }
    fn parse_lit(&mut self, lit: &str, value: JsonValue) -> Result<JsonValue, String> {
        for want in lit.chars() {
            if self.bump() != Some(want) {
                return Err(format!(
                    "JSON parse error at offset {}: bad literal",
                    self.pos
                ));
            }
        }
        Ok(value)
    }
}

pub fn parse_json(text: &str) -> Result<JsonValue, String> {
    let mut p = JsonParser {
        chars: text.chars().collect(),
        pos: 0,
    };
    let v = p.parse_value()?;
    p.skip_ws();
    if p.pos != p.chars.len() {
        return Err(format!(
            "JSON parse error at offset {}: trailing characters",
            p.pos
        ));
    }
    Ok(v)
}

// ---------- snapshots ----------

#[derive(Debug, Default, Clone)]
pub struct LangSnap {
    pub files: u64,
    pub code: u64,
}

#[derive(Debug, Default, Clone)]
pub struct Snapshot {
    pub root: String,
    pub files: u64,
    pub lines: u64,
    pub code: u64,
    pub blank: u64,
    pub comment: u64,
    pub bytes: u64,
    pub markers: [u64; 4],
    pub languages: BTreeMap<String, LangSnap>,
    pub clones: u64,
    pub file_cycles: u64,
    pub package_cycles: u64,
    pub max_file_code: u64,
    pub max_function_len: u64,
    /// path -> churn, from the (top-N limited) git hotspots list.
    pub hotspots: BTreeMap<String, u64>,
}

impl Snapshot {
    pub fn marker_total(&self) -> u64 {
        self.markers.iter().sum()
    }
}

/// Snapshot the current scan. `top_n` bounds the clones/hotspots lists
/// exactly like the JSON report does, so a baseline generated with the
/// same `--top` compares apples to apples.
pub fn snapshot(report: &ScanReport, top_n: usize) -> Snapshot {
    let files = &report.files;
    let (lines, code, blank, comment, bytes) = totals(files);
    let mut markers = [0u64; 4];
    for f in files {
        for (i, m) in f.markers.iter().enumerate() {
            markers[i] += *m as u64;
        }
    }
    let mut languages = BTreeMap::new();
    for l in by_language(files) {
        languages.insert(
            l.name,
            LangSnap {
                files: l.files as u64,
                code: l.code as u64,
            },
        );
    }
    let graph = build_graph(files);
    let mut hotspots = BTreeMap::new();
    if let Some(git) = &report.git {
        for h in git_hotspots(files, git, top_n) {
            hotspots.insert(h.path, h.churn);
        }
    }
    Snapshot {
        root: report.root.display().to_string(),
        files: files.len() as u64,
        lines: lines as u64,
        code: code as u64,
        blank: blank as u64,
        comment: comment as u64,
        bytes,
        markers,
        languages,
        clones: clone_pairs(files, top_n).len() as u64,
        file_cycles: graph.cycles.len() as u64,
        package_cycles: graph.package_cycles.len() as u64,
        max_file_code: files.iter().map(|f| f.code as u64).max().unwrap_or(0),
        max_function_len: function_stats(files).max_len as u64,
        hotspots,
    }
}

fn get_u64(obj: &JsonValue, key: &str) -> u64 {
    obj.get(key).and_then(|v| v.as_u64()).unwrap_or(0)
}

/// Build a snapshot from a previously generated JSON report.
pub fn snapshot_from_json(text: &str) -> Result<Snapshot, String> {
    let root = parse_json(text)?;
    let totals_obj = root
        .get("totals")
        .ok_or_else(|| "baseline JSON missing \"totals\"".to_string())?;
    let mut markers = [0u64; 4];
    if let Some(m) = totals_obj.get("markers") {
        for (i, name) in MARKERS.iter().enumerate() {
            markers[i] = get_u64(m, &name.to_ascii_lowercase());
        }
    }
    let mut languages = BTreeMap::new();
    if let Some(arr) = root.get("languages").and_then(|v| v.as_arr()) {
        for e in arr {
            if let Some(name) = e.get("name").and_then(|v| v.as_str()) {
                languages.insert(
                    name.to_string(),
                    LangSnap {
                        files: get_u64(e, "files"),
                        code: get_u64(e, "code"),
                    },
                );
            }
        }
    }
    let max_file_code = root
        .get("largest_files")
        .and_then(|v| v.as_arr())
        .map(|arr| arr.iter().map(|e| get_u64(e, "code")).max().unwrap_or(0))
        .unwrap_or(0);
    let mut hotspots = BTreeMap::new();
    if let Some(arr) = root
        .get("git")
        .and_then(|g| g.get("hotspots"))
        .and_then(|v| v.as_arr())
    {
        for e in arr {
            if let Some(path) = e.get("path").and_then(|v| v.as_str()) {
                hotspots.insert(path.to_string(), get_u64(e, "churn"));
            }
        }
    }
    Ok(Snapshot {
        root: root
            .get("root")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        files: get_u64(totals_obj, "files"),
        lines: get_u64(totals_obj, "lines"),
        code: get_u64(totals_obj, "code"),
        blank: get_u64(totals_obj, "blank"),
        comment: get_u64(totals_obj, "comment"),
        bytes: get_u64(totals_obj, "bytes"),
        markers,
        languages,
        clones: root
            .get("clones")
            .and_then(|v| v.as_arr())
            .map(|a| a.len() as u64)
            .unwrap_or(0),
        file_cycles: root
            .get("imports")
            .and_then(|i| i.get("cycles"))
            .and_then(|v| v.as_arr())
            .map(|a| a.len() as u64)
            .unwrap_or(0),
        package_cycles: root
            .get("imports")
            .and_then(|i| i.get("package_cycles"))
            .and_then(|v| v.as_arr())
            .map(|a| a.len() as u64)
            .unwrap_or(0),
        max_file_code,
        max_function_len: root
            .get("functions")
            .map(|f| get_u64(f, "max_len"))
            .unwrap_or(0),
        hotspots,
    })
}

pub fn load_baseline(path: &Path) -> Result<Snapshot, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read baseline {}: {e}", path.display()))?;
    snapshot_from_json(&text).map_err(|e| format!("invalid baseline {}: {e}", path.display()))
}

// ---------- diff ----------

#[derive(Debug, Clone, Copy)]
pub struct MetricDelta {
    pub baseline: i64,
    pub current: i64,
}

impl MetricDelta {
    pub fn delta(&self) -> i64 {
        self.current - self.baseline
    }
}

#[derive(Debug, Clone)]
pub struct LangDelta {
    pub name: String,
    pub baseline_files: i64,
    pub current_files: i64,
    pub baseline_code: i64,
    pub current_code: i64,
}

impl LangDelta {
    pub fn delta_code(&self) -> i64 {
        self.current_code - self.baseline_code
    }
}

#[derive(Debug, Clone)]
pub struct HotspotDelta {
    pub path: String,
    pub baseline: i64,
    pub current: i64,
    pub is_new: bool,
}

impl HotspotDelta {
    pub fn delta(&self) -> i64 {
        self.current - self.baseline
    }
}

#[derive(Debug)]
pub struct DiffReport {
    pub baseline_root: String,
    pub files: MetricDelta,
    pub lines: MetricDelta,
    pub code: MetricDelta,
    pub blank: MetricDelta,
    pub comment: MetricDelta,
    pub bytes: MetricDelta,
    pub markers: [MetricDelta; 4],
    pub markers_total: MetricDelta,
    pub clones: MetricDelta,
    pub file_cycles: MetricDelta,
    pub package_cycles: MetricDelta,
    pub max_file_code: MetricDelta,
    pub max_function_len: MetricDelta,
    pub languages: Vec<LangDelta>,
    pub hotspots: Vec<HotspotDelta>,
}

fn md(baseline: u64, current: u64) -> MetricDelta {
    MetricDelta {
        baseline: baseline as i64,
        current: current as i64,
    }
}

pub fn diff(baseline: &Snapshot, current: &Snapshot) -> DiffReport {
    let mut languages: Vec<LangDelta> = Vec::new();
    let mut names: Vec<&String> = baseline.languages.keys().collect();
    names.extend(
        current
            .languages
            .keys()
            .filter(|k| !baseline.languages.contains_key(*k)),
    );
    for name in names {
        let b = baseline.languages.get(name);
        let c = current.languages.get(name);
        languages.push(LangDelta {
            name: name.clone(),
            baseline_files: b.map(|l| l.files as i64).unwrap_or(0),
            current_files: c.map(|l| l.files as i64).unwrap_or(0),
            baseline_code: b.map(|l| l.code as i64).unwrap_or(0),
            current_code: c.map(|l| l.code as i64).unwrap_or(0),
        });
    }
    languages.sort_by(|a, b| {
        b.delta_code()
            .unsigned_abs()
            .cmp(&a.delta_code().unsigned_abs())
            .then_with(|| a.name.cmp(&b.name))
    });
    let mut hotspots: Vec<HotspotDelta> = current
        .hotspots
        .iter()
        .map(|(path, churn)| {
            let base = baseline.hotspots.get(path).copied();
            HotspotDelta {
                path: path.clone(),
                baseline: base.unwrap_or(0) as i64,
                current: *churn as i64,
                is_new: base.is_none(),
            }
        })
        .collect();
    hotspots.sort_by(|a, b| b.current.cmp(&a.current).then_with(|| a.path.cmp(&b.path)));
    hotspots.truncate(10);
    DiffReport {
        baseline_root: baseline.root.clone(),
        files: md(baseline.files, current.files),
        lines: md(baseline.lines, current.lines),
        code: md(baseline.code, current.code),
        blank: md(baseline.blank, current.blank),
        comment: md(baseline.comment, current.comment),
        bytes: md(baseline.bytes, current.bytes),
        markers: [
            md(baseline.markers[0], current.markers[0]),
            md(baseline.markers[1], current.markers[1]),
            md(baseline.markers[2], current.markers[2]),
            md(baseline.markers[3], current.markers[3]),
        ],
        markers_total: md(baseline.marker_total(), current.marker_total()),
        clones: md(baseline.clones, current.clones),
        file_cycles: md(baseline.file_cycles, current.file_cycles),
        package_cycles: md(baseline.package_cycles, current.package_cycles),
        max_file_code: md(baseline.max_file_code, current.max_file_code),
        max_function_len: md(baseline.max_function_len, current.max_function_len),
        languages,
        hotspots,
    }
}

// ---------- fail-on rules ----------

pub const NUMERIC_METRICS: [&str; 12] = [
    "files",
    "lines",
    "code",
    "blank",
    "comment",
    "bytes",
    "markers",
    "clones",
    "cycles",
    "package_cycles",
    "max_file_code",
    "max_function_len",
];

pub const SPECIAL_RULES: [&str; 5] = [
    "markers_increased",
    "code_increased",
    "code_decreased",
    "cycles_increased",
    "clones_increased",
];

#[derive(Debug, Clone)]
pub struct FailRule {
    pub expr: String,
    pub metric: String,
    pub op: String,
    pub value: i64,
}

pub fn parse_fail_rules(exprs: &[String], has_diff: bool) -> Result<Vec<FailRule>, String> {
    let mut rules = Vec::new();
    for expr in exprs {
        let e = expr.trim();
        if SPECIAL_RULES.contains(&e) {
            if !has_diff {
                return Err(format!(
                    "fail-on rule {e} requires a baseline (--diff or config baseline)"
                ));
            }
            rules.push(FailRule {
                expr: e.to_string(),
                metric: e.to_string(),
                op: String::new(),
                value: 0,
            });
            continue;
        }
        let mut found: Option<(&str, usize)> = None;
        for op in [">=", "<=", "==", "!=", ">", "<"] {
            if let Some(pos) = e.find(op) {
                found = Some((op, pos));
                break;
            }
        }
        let Some((op, pos)) = found else {
            return Err(format!(
                "invalid fail-on rule: {expr} (expected <metric><op><number> or one of {})",
                SPECIAL_RULES.join(", ")
            ));
        };
        let metric = e[..pos].trim().to_ascii_lowercase();
        if !NUMERIC_METRICS.contains(&metric.as_str()) {
            return Err(format!(
                "invalid fail-on rule: {expr} (unknown metric {metric}; expected one of {})",
                NUMERIC_METRICS.join(", ")
            ));
        }
        let value: i64 = e[pos + op.len()..]
            .trim()
            .parse()
            .map_err(|_| format!("invalid fail-on rule: {expr} (bad number)"))?;
        rules.push(FailRule {
            expr: e.to_string(),
            metric,
            op: op.to_string(),
            value,
        });
    }
    Ok(rules)
}

pub fn metric_value(s: &Snapshot, metric: &str) -> i64 {
    match metric {
        "files" => s.files as i64,
        "lines" => s.lines as i64,
        "code" => s.code as i64,
        "blank" => s.blank as i64,
        "comment" => s.comment as i64,
        "bytes" => s.bytes as i64,
        "markers" => s.marker_total() as i64,
        "clones" => s.clones as i64,
        "cycles" => s.file_cycles as i64,
        "package_cycles" => s.package_cycles as i64,
        "max_file_code" => s.max_file_code as i64,
        "max_function_len" => s.max_function_len as i64,
        _ => 0,
    }
}

/// Returns human-readable descriptions of triggered rules (empty = pass).
pub fn evaluate_fail_rules(
    rules: &[FailRule],
    current: &Snapshot,
    diff: Option<&DiffReport>,
) -> Vec<String> {
    let mut triggered = Vec::new();
    for r in rules {
        if r.op.is_empty() {
            let Some(d) = diff else { continue };
            let hit = match r.metric.as_str() {
                "markers_increased" => d.markers_total.delta() > 0,
                "code_increased" => d.code.delta() > 0,
                "code_decreased" => d.code.delta() < 0,
                "cycles_increased" => d.file_cycles.delta() > 0,
                "clones_increased" => d.clones.delta() > 0,
                _ => false,
            };
            if hit {
                triggered.push(format!("{} (triggered)", r.expr));
            }
            continue;
        }
        let v = metric_value(current, &r.metric);
        let hit = match r.op.as_str() {
            ">" => v > r.value,
            ">=" => v >= r.value,
            "<" => v < r.value,
            "<=" => v <= r.value,
            "==" => v == r.value,
            "!=" => v != r.value,
            _ => false,
        };
        if hit {
            triggered.push(format!("{} (current {})", r.expr, v));
        }
    }
    triggered
}
