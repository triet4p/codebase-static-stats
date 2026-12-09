//! CLI parsing, usage text and cross-platform browser opening.

use crate::collect::ScanOptions;
use crate::report;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Html,
    Json,
    Text,
    Markdown,
    Csv,
    Sarif,
}

pub struct Cli {
    pub root: PathBuf,
    pub output: Option<PathBuf>,
    pub format: Format,
    pub format_explicit: bool,
    pub no_open: bool,
    pub opts: ScanOptions,
    pub top_n: usize,
    pub top_explicit: bool,
    pub max_file_size_explicit: bool,
    pub config: Option<PathBuf>,
    pub diff: Option<PathBuf>,
    pub fail_on: Vec<String>,
    pub exclude_paths: Vec<String>,
}

const USAGE: &str = "\
codebase-stats — static codebase statistics

USAGE:
    codebase-stats [PATH] [OPTIONS]

ARGS:
    PATH                     Directory to scan (default: current directory)

OPTIONS:
    -o, --output <FILE>      Report file (default: codebase-stats.html / .json / .md / .csv / .sarif)
        --format <FMT>       html (default), json, text (stdout), md, csv, or sarif
        --no-open            Do not open the HTML report in a browser
        --hidden             Include hidden files/directories
        --no-gitignore       Ignore .gitignore rules while walking
        --no-git             Skip git history (hotspots and contributors)
        --git-since <DATE>   Only count git history since DATE (git date format)
        --max-file-size <S>  Skip files larger than S (e.g. 5MB, 500KB, 1048576)
        --top <N>            Rows in top lists (default: 20)
        --config <FILE>      Config file (default: <PATH>/.codebase-stats.toml if present)
        --diff <BASELINE>    Compare against a previous JSON report and show deltas
        --fail-on <RULE>     Exit 1 when a rule triggers, e.g. cycles>0, markers>100,
                             markers_increased (repeatable; see README)
        --exclude <PATTERN>  Exclude a path pattern (repeatable; bare name matches any
                             path component, a/b is a prefix, * is a wildcard)
";

pub fn parse_size(s: &str) -> Result<u64, String> {
    let t = s.trim().to_ascii_uppercase();
    let (num, mult) = if let Some(v) = t.strip_suffix("MB") {
        (v, 1024 * 1024)
    } else if let Some(v) = t.strip_suffix("KB") {
        (v, 1024)
    } else if let Some(v) = t.strip_suffix('M') {
        (v, 1024 * 1024)
    } else if let Some(v) = t.strip_suffix('K') {
        (v, 1024)
    } else if let Some(v) = t.strip_suffix('B') {
        (v, 1)
    } else {
        (t.as_str(), 1)
    };
    num.trim()
        .parse::<u64>()
        .map(|n| n * mult)
        .map_err(|_| format!("invalid size: {s}"))
}

pub fn parse_args(args: &[String]) -> Result<Option<Cli>, String> {
    let mut cli = Cli {
        root: PathBuf::from("."),
        output: None,
        format: Format::Html,
        format_explicit: false,
        no_open: false,
        opts: ScanOptions::default(),
        top_n: 20,
        top_explicit: false,
        max_file_size_explicit: false,
        config: None,
        diff: None,
        fail_on: Vec::new(),
        exclude_paths: Vec::new(),
    };
    let mut i = 0;
    let mut seen_root = false;
    while i < args.len() {
        let a = &args[i];
        let mut inline_val: Option<String> = None;
        let flag = if let Some(eq) = a.find('=') {
            if a.starts_with("--") {
                inline_val = Some(a[eq + 1..].to_string());
                &a[..eq]
            } else {
                a.as_str()
            }
        } else {
            a.as_str()
        };
        let next = |i: &mut usize, inline: &Option<String>| -> Result<String, String> {
            if let Some(v) = inline {
                return Ok(v.clone());
            }
            *i += 1;
            args.get(*i)
                .cloned()
                .ok_or_else(|| format!("missing value for {flag}"))
        };
        match flag {
            "-h" | "--help" => return Ok(None),
            "-V" | "--version" => {
                println!("codebase-stats {VERSION}");
                return Ok(None);
            }
            "-o" | "--output" => cli.output = Some(PathBuf::from(next(&mut i, &inline_val)?)),
            "--format" => {
                cli.format_explicit = true;
                cli.format = match next(&mut i, &inline_val)?.to_ascii_lowercase().as_str() {
                    "html" => Format::Html,
                    "json" => Format::Json,
                    "text" | "txt" => Format::Text,
                    "md" | "markdown" => Format::Markdown,
                    "csv" => Format::Csv,
                    "sarif" => Format::Sarif,
                    other => {
                        return Err(format!(
                            "unknown format: {other} (expected html, json, text, md, csv, sarif)"
                        ))
                    }
                }
            }
            "--no-open" => cli.no_open = true,
            "--hidden" => cli.opts.include_hidden = true,
            "--no-gitignore" => cli.opts.respect_gitignore = false,
            "--no-git" => cli.opts.use_git = false,
            "--git-since" => cli.opts.git_since = Some(next(&mut i, &inline_val)?),
            "--max-file-size" => {
                cli.max_file_size_explicit = true;
                cli.opts.max_file_size = parse_size(&next(&mut i, &inline_val)?)?;
            }
            "--top" => {
                cli.top_explicit = true;
                cli.top_n = next(&mut i, &inline_val)?
                    .parse()
                    .map_err(|_| "--top expects a number".to_string())?
            }
            "--config" => cli.config = Some(PathBuf::from(next(&mut i, &inline_val)?)),
            "--diff" => cli.diff = Some(PathBuf::from(next(&mut i, &inline_val)?)),
            "--fail-on" => cli.fail_on.push(next(&mut i, &inline_val)?),
            "--exclude" => cli.exclude_paths.push(next(&mut i, &inline_val)?),
            _ if flag.starts_with('-') => return Err(format!("unknown option: {flag}")),
            _ => {
                if seen_root {
                    return Err(format!("unexpected argument: {flag}"));
                }
                seen_root = true;
                cli.root = PathBuf::from(flag);
            }
        }
        i += 1;
    }
    Ok(Some(cli))
}

/// Open a file in the default browser/application, cross-platform.
pub fn open_in_browser(path: &Path) -> Result<(), String> {
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let target = abs.to_string_lossy().into_owned();
    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut c = std::process::Command::new("cmd");
        c.args(["/C", "start", "", &target]);
        c
    };
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = std::process::Command::new("open");
        c.arg(&target);
        c
    };
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let mut cmd = {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(&target);
        c
    };
    cmd.stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn run() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut cli = match parse_args(&args) {
        Ok(Some(c)) => c,
        Ok(None) => return ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };

    let root = cli.root.clone();
    if !root.is_dir() {
        eprintln!("error: {} is not a directory", root.display());
        return ExitCode::FAILURE;
    }

    let cfg = match crate::config::load(cli.config.as_deref(), &root) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    apply_config(&mut cli, &cfg);
    let baseline_path: Option<PathBuf> = cli.diff.clone().or_else(|| {
        cfg.baseline.as_ref().map(|b| {
            let p = PathBuf::from(b);
            if p.is_absolute() {
                p
            } else if let Some(dir) = &cfg.dir {
                dir.join(p)
            } else {
                p
            }
        })
    });
    let fail_rules =
        match crate::analysis::diff::parse_fail_rules(&cli.fail_on, baseline_path.is_some()) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::from(2);
            }
        };

    // Default output lives in the cwd so re-running on the repo itself
    // never feeds back into the scan (and is excluded explicitly anyway).
    let output_path: Option<PathBuf> = match cli.format {
        Format::Html => Some(
            cli.output
                .clone()
                .unwrap_or_else(|| PathBuf::from("codebase-stats.html")),
        ),
        Format::Json => Some(
            cli.output
                .clone()
                .unwrap_or_else(|| PathBuf::from("codebase-stats.json")),
        ),
        Format::Markdown => Some(
            cli.output
                .clone()
                .unwrap_or_else(|| PathBuf::from("codebase-stats.md")),
        ),
        Format::Csv => Some(
            cli.output
                .clone()
                .unwrap_or_else(|| PathBuf::from("codebase-stats.csv")),
        ),
        Format::Sarif => Some(
            cli.output
                .clone()
                .unwrap_or_else(|| PathBuf::from("codebase-stats.sarif")),
        ),
        Format::Text => cli.output.clone(),
    };

    let mut opts = cli.opts.clone();
    opts.exclude_paths = cli.exclude_paths.clone();
    opts.exclude_languages = cfg.exclude_languages.clone();
    if let Some(p) = &output_path {
        let abs = std::env::current_dir()
            .map(|cwd| cwd.join(p))
            .unwrap_or_else(|_| p.clone());
        opts.exclude = Some(abs);
    }

    let report = crate::collect::scan(&root, &opts);

    let current_snap = crate::analysis::diff::snapshot(&report, cli.top_n);
    let diff_report: Option<crate::analysis::diff::DiffReport> = match &baseline_path {
        Some(p) => match crate::analysis::diff::load_baseline(p) {
            Ok(base) => Some(crate::analysis::diff::diff(&base, &current_snap)),
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::from(2);
            }
        },
        None => None,
    };
    let triggered = crate::analysis::diff::evaluate_fail_rules(
        &fail_rules,
        &current_snap,
        diff_report.as_ref(),
    );

    let rendered = match cli.format {
        Format::Html => report::render_html(&report, cli.top_n, diff_report.as_ref()),
        Format::Json => report::render_json(&report, cli.top_n, diff_report.as_ref()),
        Format::Text => report::render_text(&report, diff_report.as_ref()),
        Format::Markdown => report::render_md(&report, cli.top_n, diff_report.as_ref()),
        Format::Csv => report::render_csv(&report),
        Format::Sarif => report::render_sarif(&report, cli.top_n),
    };

    match &output_path {
        Some(p) => {
            if let Some(parent) = p.parent() {
                if !parent.as_os_str().is_empty() {
                    if let Err(e) = std::fs::create_dir_all(parent) {
                        eprintln!("error: cannot create {}: {e}", parent.display());
                        return ExitCode::FAILURE;
                    }
                }
            }
            if let Err(e) = std::fs::write(p, &rendered) {
                eprintln!("error: cannot write {}: {e}", p.display());
                return ExitCode::FAILURE;
            }
            println!("{} -> {}", cli.format_label(), p.display());
            if cli.format == Format::Html && !cli.no_open {
                if let Err(e) = open_in_browser(p) {
                    eprintln!(
                        "warning: could not open browser ({e}); open {} manually",
                        p.display()
                    );
                }
            }
        }
        None => print!("{rendered}"),
    }
    if !triggered.is_empty() {
        for t in &triggered {
            eprintln!("fail-on: {t}");
        }
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

/// Config provides defaults; explicitly-set CLI flags win. Boolean
/// CLI flags can only turn options on, so config booleans are OR-ed in.
fn apply_config(cli: &mut Cli, cfg: &crate::config::Config) {
    if !cli.format_explicit {
        if let Some(f) = cfg.format {
            cli.format = f;
        }
    }
    if !cli.top_explicit {
        if let Some(t) = cfg.top {
            cli.top_n = t;
        }
    }
    if !cli.max_file_size_explicit {
        if let Some(m) = cfg.max_file_size {
            cli.opts.max_file_size = m;
        }
    }
    if cfg.hidden {
        cli.opts.include_hidden = true;
    }
    if cfg.no_gitignore {
        cli.opts.respect_gitignore = false;
    }
    if cfg.no_open {
        cli.no_open = true;
    }
    if cfg.no_git {
        cli.opts.use_git = false;
    }
    if cli.opts.git_since.is_none() {
        cli.opts.git_since = cfg.git_since.clone();
    }
    cli.fail_on.extend(cfg.fail_on.iter().cloned());
    cli.exclude_paths.extend(cfg.exclude_paths.iter().cloned());
}

impl Cli {
    fn format_label(&self) -> &'static str {
        match self.format {
            Format::Html => "HTML report written",
            Format::Json => "JSON report written",
            Format::Text => "Text report written",
            Format::Markdown => "Markdown report written",
            Format::Csv => "CSV report written",
            Format::Sarif => "SARIF report written",
        }
    }
}
