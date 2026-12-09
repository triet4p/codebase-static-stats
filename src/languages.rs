//! Language detection by extension / special filename, plus the comment
//! syntax needed to split lines into code / blank / comment.

use crate::collect::FileStat;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LangDef {
    pub name: &'static str,
    pub line_comments: &'static [&'static str],
    pub block_comment: Option<(&'static str, &'static str)>,
}

pub const OTHER: LangDef = LangDef {
    name: "Other",
    line_comments: &[],
    block_comment: None,
};

macro_rules! lang {
    ($name:expr, [$($lc:expr),* $(,)?], $block:expr) => {
        LangDef { name: $name, line_comments: &[$($lc),*], block_comment: $block }
    };
}

/// (extension, definition) — extensions are matched lowercase.
const BY_EXT: &[(&str, LangDef)] = &[
    ("rs", lang!("Rust", ["//"], Some(("/*", "*/")))),
    ("py", lang!("Python", ["#"], None)),
    ("pyw", lang!("Python", ["#"], None)),
    ("js", lang!("JavaScript", ["//"], Some(("/*", "*/")))),
    ("mjs", lang!("JavaScript", ["//"], Some(("/*", "*/")))),
    ("cjs", lang!("JavaScript", ["//"], Some(("/*", "*/")))),
    ("jsx", lang!("JavaScript", ["//"], Some(("/*", "*/")))),
    ("ts", lang!("TypeScript", ["//"], Some(("/*", "*/")))),
    ("mts", lang!("TypeScript", ["//"], Some(("/*", "*/")))),
    ("cts", lang!("TypeScript", ["//"], Some(("/*", "*/")))),
    ("tsx", lang!("TypeScript", ["//"], Some(("/*", "*/")))),
    ("go", lang!("Go", ["//"], Some(("/*", "*/")))),
    ("c", lang!("C", ["//"], Some(("/*", "*/")))),
    ("h", lang!("C/C++ Header", ["//"], Some(("/*", "*/")))),
    ("cpp", lang!("C++", ["//"], Some(("/*", "*/")))),
    ("cxx", lang!("C++", ["//"], Some(("/*", "*/")))),
    ("cc", lang!("C++", ["//"], Some(("/*", "*/")))),
    ("hpp", lang!("C++", ["//"], Some(("/*", "*/")))),
    ("hh", lang!("C++", ["//"], Some(("/*", "*/")))),
    ("cs", lang!("C#", ["//"], Some(("/*", "*/")))),
    ("java", lang!("Java", ["//"], Some(("/*", "*/")))),
    ("kt", lang!("Kotlin", ["//"], Some(("/*", "*/")))),
    ("kts", lang!("Kotlin", ["//"], Some(("/*", "*/")))),
    ("swift", lang!("Swift", ["//"], Some(("/*", "*/")))),
    ("dart", lang!("Dart", ["//"], Some(("/*", "*/")))),
    ("scala", lang!("Scala", ["//"], Some(("/*", "*/")))),
    ("sc", lang!("Scala", ["//"], Some(("/*", "*/")))),
    ("php", lang!("PHP", ["//", "#"], Some(("/*", "*/")))),
    ("rb", lang!("Ruby", ["#"], None)),
    ("pl", lang!("Perl", ["#"], None)),
    ("pm", lang!("Perl", ["#"], None)),
    ("sh", lang!("Shell", ["#"], None)),
    ("bash", lang!("Shell", ["#"], None)),
    ("zsh", lang!("Shell", ["#"], None)),
    ("ps1", lang!("PowerShell", ["#"], Some(("<#", "#>")))),
    ("psm1", lang!("PowerShell", ["#"], Some(("<#", "#>")))),
    ("r", lang!("R", ["#"], None)),
    ("jl", lang!("Julia", ["#"], Some(("#=", "=#")))),
    ("ex", lang!("Elixir", ["#"], None)),
    ("exs", lang!("Elixir", ["#"], None)),
    ("erl", lang!("Erlang", ["%"], None)),
    ("clj", lang!("Clojure", [";"], None)),
    ("cljs", lang!("Clojure", [";"], None)),
    ("lua", lang!("Lua", ["--"], Some(("--[[", "]]")))),
    ("hs", lang!("Haskell", ["--"], Some(("{-", "-}")))),
    ("sql", lang!("SQL", ["--"], Some(("/*", "*/")))),
    ("html", lang!("HTML", [], Some(("<!--", "-->")))),
    ("htm", lang!("HTML", [], Some(("<!--", "-->")))),
    ("xml", lang!("XML", [], Some(("<!--", "-->")))),
    ("svg", lang!("XML", [], Some(("<!--", "-->")))),
    ("vue", lang!("Vue", [], Some(("<!--", "-->")))),
    ("css", lang!("CSS", [], Some(("/*", "*/")))),
    ("scss", lang!("SCSS", ["//"], Some(("/*", "*/")))),
    ("less", lang!("Less", ["//"], Some(("/*", "*/")))),
    ("json", lang!("JSON", [], None)),
    ("jsonc", lang!("JSONC", ["//"], Some(("/*", "*/")))),
    ("toml", lang!("TOML", ["#"], None)),
    ("ini", lang!("INI", ["#", ";"], None)),
    ("yml", lang!("YAML", ["#"], None)),
    ("yaml", lang!("YAML", ["#"], None)),
    ("md", lang!("Markdown", [], Some(("<!--", "-->")))),
    ("markdown", lang!("Markdown", [], Some(("<!--", "-->")))),
    ("txt", lang!("Text", [], None)),
    ("log", lang!("Text", [], None)),
    ("svelte", lang!("Svelte", [], Some(("<!--", "-->")))),
    ("zig", lang!("Zig", ["//"], None)),
    ("nim", lang!("Nim", ["#"], Some(("#[", "]#")))),
    ("ml", lang!("OCaml", [], Some(("(*", "*)")))),
    ("fs", lang!("F#", ["//"], Some(("(*", "*)")))),
    ("pas", lang!("Pascal", ["//", "{"], Some(("(*", "*)")))),
    ("asm", lang!("Assembly", [";", "#"], None)),
    ("dockerfile", lang!("Dockerfile", ["#"], None)),
];

/// Special filenames (matched case-insensitively) that win over extension.
fn by_filename(name: &str) -> Option<LangDef> {
    Some(match name.to_ascii_lowercase().as_str() {
        "dockerfile" => LangDef {
            name: "Dockerfile",
            line_comments: &["#"],
            block_comment: None,
        },
        "makefile" | "gnumakefile" => LangDef {
            name: "Makefile",
            line_comments: &["#"],
            block_comment: None,
        },
        "cmakelists.txt" => LangDef {
            name: "CMake",
            line_comments: &["#"],
            block_comment: None,
        },
        ".gitignore" | ".dockerignore" | ".editorconfig" => LangDef {
            name: "Config",
            line_comments: &["#"],
            block_comment: None,
        },
        "license" | "license-mit" | "license-apache" => LangDef {
            name: "Text",
            line_comments: &[],
            block_comment: None,
        },
        "cargo.lock" | "package-lock.json" | "yarn.lock" | "pnpm-lock.yaml" | "poetry.lock"
        | "composer.lock" | "gemfile.lock" => LangDef {
            name: "Lockfile",
            line_comments: &[],
            block_comment: None,
        },
        _ => return None,
    })
}

pub fn detect(path: &Path) -> LangDef {
    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
        if let Some(def) = by_filename(name) {
            return def;
        }
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext.is_empty() {
        return OTHER;
    }
    BY_EXT
        .iter()
        .find(|(e, _)| *e == ext.as_str())
        .map(|(_, d)| *d)
        .unwrap_or(OTHER)
}

pub fn extension_of(path: &Path) -> String {
    match path.extension().and_then(|e| e.to_str()) {
        Some(e) if !e.is_empty() => format!(".{}", e.to_ascii_lowercase()),
        None => path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("(no ext)")
            .to_ascii_lowercase(),
        Some(_) => "(no ext)".to_string(),
    }
}

/// Keywords that introduce a named function/method in each language.
/// Used by the approximate function counter in `text.rs`.
pub fn fn_keywords(language: &str) -> &'static [&'static str] {
    match language {
        "Rust" => &["fn"],
        "Go" | "Swift" => &["func"],
        "Python" | "Ruby" => &["def"],
        "JavaScript" | "TypeScript" | "PHP" | "Lua" => &["function"],
        "Kotlin" => &["fun"],
        "Shell" | "PowerShell" => &["function"],
        "Julia" => &["function"],
        _ => &[],
    }
}

/// Languages where a C-style declaration (`type name(args) {`) is also
/// recognised as a function start.
pub fn is_c_style(language: &str) -> bool {
    matches!(
        language,
        "Java"
            | "C"
            | "C++"
            | "C#"
            | "C/C++ Header"
            | "Kotlin"
            | "Dart"
            | "Scala"
            | "JavaScript"
            | "TypeScript"
    )
}

/// Stable hue (0-360) for a language/category, for chart series colours.
pub fn hue_for(name: &str) -> u16 {
    let h: u32 = name
        .bytes()
        .fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    (h % 360) as u16
}

/// Stable colour for a language, picked by hashing its name.
pub fn color_for(name: &str) -> &'static str {
    const PALETTE: &[&str] = &[
        "#e05d44", "#fe8e22", "#f2c94c", "#7bc47f", "#3fa7d6", "#6c7bd6", "#bb6bd9", "#e56aa0",
        "#4ecdc4", "#45b97c", "#f2994a", "#9b51e0",
    ];
    let h: u32 = name
        .bytes()
        .fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    PALETTE[(h as usize) % PALETTE.len()]
}

/// Directory names that mark a file as test code (see `is_test_file`).
const TEST_DIRS: [&str; 6] = ["test", "tests", "__tests__", "spec", "specs", "testing"];

/// True when any path segment is a test directory, or the file name
/// follows a common test naming convention (`test_*.rs`, `*.test.ts`,
/// `*_test.go`, `*.spec.js`, ...).
pub fn is_test_file(rel_path: &str) -> bool {
    let lower = rel_path.to_ascii_lowercase().replace('\\', "/");
    let segments: Vec<&str> = lower.split('/').collect();
    if segments[..segments.len().saturating_sub(1)]
        .iter()
        .any(|s| TEST_DIRS.contains(s))
    {
        return true;
    }
    let file = segments.last().copied().unwrap_or("");
    let stem = file.rsplit_once('.').map(|(s, _)| s).unwrap_or(file);
    file.starts_with("test_")
        || file.starts_with("test-")
        || file.starts_with("test.")
        || stem == "test"
        || stem == "tests"
        || stem.ends_with("_test")
        || stem.ends_with("_tests")
        || stem.ends_with(".test")
        || stem.ends_with("_spec")
        || stem.ends_with(".spec")
}
#[derive(Debug, Default, Clone)]
pub struct TestGaps {
    /// Production files with no conventionally paired test file.
    pub prod_without_test: Vec<String>,
    /// Test files containing no assert/expect line.
    pub tests_without_assert: Vec<String>,
}

const NON_CODE_LANGS: [&str; 12] = [
    "Other",
    "Text",
    "Lockfile",
    "Markdown",
    "JSON",
    "TOML",
    "YAML",
    "XML",
    "CSV",
    "Dockerfile",
    "Makefile",
    "Config",
];

fn stem_core(path: &str) -> String {
    let base = path.rsplit('/').next().unwrap_or(path);
    let mut stem = base;
    if let Some(s) = stem.strip_suffix(".d.ts") {
        stem = s;
    } else if let Some(pos) = stem.rfind('.') {
        stem = &stem[..pos];
    }
    // CamelCase suffixes (FooTest) before lowercasing, so words like
    // "latest" are not mangled.
    if let Some(s) = stem.strip_suffix("Test") {
        if !s.is_empty() {
            stem = s;
        }
    } else if let Some(s) = stem.strip_suffix("Spec") {
        if !s.is_empty() {
            stem = s;
        }
    }
    let mut s = stem.to_ascii_lowercase();
    for suf in ["_test", "-test", ".test", "_spec", "-spec", ".spec"] {
        if let Some(x) = s.strip_suffix(suf) {
            if !x.is_empty() {
                s = x.to_string();
                break;
            }
        }
    }
    for pre in ["tests_", "tests-", "test_", "test-", "spec_"] {
        if let Some(x) = s.strip_prefix(pre) {
            if !x.is_empty() {
                s = x.to_string();
                break;
            }
        }
    }
    s.chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

fn parent_rest(path: &str, is_test: bool) -> String {
    let parent = match path.rfind('/') {
        Some(i) => &path[..i],
        None => "",
    };
    let mut segs: Vec<&str> = parent.split('/').filter(|s| !s.is_empty()).collect();
    if !segs.is_empty() {
        let first = segs[0];
        let drop = if is_test {
            matches!(
                first,
                "tests" | "test" | "__tests__" | "spec" | "specs" | "src" | "lib"
            )
        } else {
            matches!(first, "src" | "lib" | "source" | "app")
        };
        if drop {
            segs.remove(0);
        }
        // Mirror layouts (tests/unit/<mod>/) pair with src/<mod>/.
        if is_test && segs.first() == Some(&"unit") {
            segs.remove(0);
        }
    }
    segs.join("/")
}

/// Static test-coverage gaps: production files whose core module name
/// has no paired test file (same core name and matching parent path
/// modulo a leading src/tests-style segment), and test files with no
/// assert/expect line. Entrypoint-style files (`main`, `index`, `mod`,
/// `__init__` stripped to `init`, `lib`) are not expected to pair.
pub fn test_gaps(files: &[FileStat]) -> TestGaps {
    let mut gaps = TestGaps::default();
    let mut test_keys: std::collections::HashSet<(String, String)> =
        std::collections::HashSet::new();
    for f in files.iter().filter(|f| f.is_test) {
        if f.asserts == 0 {
            gaps.tests_without_assert.push(f.rel_path.clone());
        }
        test_keys.insert((stem_core(&f.rel_path), parent_rest(&f.rel_path, true)));
    }
    for f in files.iter().filter(|f| !f.is_test) {
        if NON_CODE_LANGS.contains(&f.lang.as_str()) {
            continue;
        }
        let core = stem_core(&f.rel_path);
        if core.is_empty() || matches!(core.as_str(), "main" | "index" | "mod" | "init" | "lib") {
            continue;
        }
        let key = (core, parent_rest(&f.rel_path, false));
        if !test_keys.contains(&key) {
            gaps.prod_without_test.push(f.rel_path.clone());
        }
    }
    gaps.prod_without_test.sort();
    gaps.tests_without_assert.sort();
    gaps
}
