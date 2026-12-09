//! codebase-stats: static codebase statistics CLI.
//!
//! Scans a tree, aggregates per-language LOC and health signals, and
//! writes an HTML report (opened in the default browser) or text/JSON.

mod format;
mod html;
mod lang;
mod plain;
mod scan;

use scan::ScanOptions;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const VERSION: &str = "0.1.0";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    Html,
    Json,
    Text,
}

struct Cli {
    root: PathBuf,
    output: Option<PathBuf>,
    format: Format,
    no_open: bool,
    opts: ScanOptions,
    top_n: usize,
}

const USAGE: &str = "\
codebase-stats 0.1.0 — static codebase statistics

USAGE:
    codebase-stats [PATH] [OPTIONS]

ARGS:
    PATH                     Directory to scan (default: current directory)

OPTIONS:
    -o, --output <FILE>      Report file (default: codebase-stats.html / .json)
        --format <FMT>       html (default), json, or text (stdout)
        --no-open            Do not open the HTML report in a browser
        --hidden             Include hidden files/directories
        --no-gitignore       Ignore .gitignore rules while walking
        --max-file-size <S>  Skip files larger than S (e.g. 5MB, 500KB, 1048576)
        --top <N>            Rows in top lists (default: 20)
    -h, --help               Show this help
    -V, --version            Show version
";

fn parse_size(s: &str) -> Result<u64, String> {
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

fn parse_args(args: &[String]) -> Result<Option<Cli>, String> {
    let mut cli = Cli {
        root: PathBuf::from("."),
        output: None,
        format: Format::Html,
        no_open: false,
        opts: ScanOptions::default(),
        top_n: 20,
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
                cli.format = match next(&mut i, &inline_val)?.to_ascii_lowercase().as_str() {
                    "html" => Format::Html,
                    "json" => Format::Json,
                    "text" | "txt" => Format::Text,
                    other => {
                        return Err(format!(
                            "unknown format: {other} (expected html, json, text)"
                        ))
                    }
                }
            }
            "--no-open" => cli.no_open = true,
            "--hidden" => cli.opts.include_hidden = true,
            "--no-gitignore" => cli.opts.respect_gitignore = false,
            "--max-file-size" => cli.opts.max_file_size = parse_size(&next(&mut i, &inline_val)?)?,
            "--top" => {
                cli.top_n = next(&mut i, &inline_val)?
                    .parse()
                    .map_err(|_| "--top expects a number".to_string())?
            }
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
fn open_in_browser(path: &Path) -> Result<(), String> {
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

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cli = match parse_args(&args) {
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
        Format::Text => cli.output.clone(),
    };

    let mut opts = cli.opts.clone();
    if let Some(p) = &output_path {
        let abs = std::env::current_dir()
            .map(|cwd| cwd.join(p))
            .unwrap_or_else(|_| p.clone());
        opts.exclude = Some(abs);
    }

    let report = scan::scan(&root, &opts);

    let rendered = match cli.format {
        Format::Html => html::render(&report, cli.top_n),
        Format::Json => plain::render_json(&report, cli.top_n),
        Format::Text => plain::render_text(&report),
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
    ExitCode::SUCCESS
}

impl Cli {
    fn format_label(&self) -> &'static str {
        match self.format {
            Format::Html => "HTML report written",
            Format::Json => "JSON report written",
            Format::Text => "Text report written",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_path_and_flags() {
        let args: Vec<String> = ["repo", "--format=json", "--no-open", "--top", "5"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let cli = parse_args(&args).unwrap().unwrap();
        assert_eq!(cli.root, PathBuf::from("repo"));
        assert_eq!(cli.format, Format::Json);
        assert!(cli.no_open);
        assert_eq!(cli.top_n, 5);
    }

    #[test]
    fn parses_sizes() {
        assert_eq!(parse_size("1024").unwrap(), 1024);
        assert_eq!(parse_size("5MB").unwrap(), 5 * 1024 * 1024);
        assert_eq!(parse_size("500KB").unwrap(), 500 * 1024);
        assert!(parse_size("nope").is_err());
    }

    #[test]
    fn rejects_unknown_format_and_options() {
        assert!(parse_args(&["--format".into(), "xml".into()]).is_err());
        assert!(parse_args(&["--wat".into()]).is_err());
    }
}
