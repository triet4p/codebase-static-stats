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
    pub roots: Vec<PathBuf>,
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
    pub github: Vec<String>,
    pub github_user: Option<String>,
    pub skip_forks: bool,
    pub skip_archived: bool,
    pub github_limit: Option<usize>,
    pub clone_dir: Option<PathBuf>,
    pub keep_clones: bool,
    pub list_repos: bool,
}

const USAGE: &str = "\
codebase-stats — static codebase statistics

USAGE:
codebase-stats [PATH]... [OPTIONS]

ARGS:
    PATH...                  Directories to scan, repeatable (default: current directory)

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
        --github <SPEC>      Also scan a GitHub repo: owner/repo, git URL, or git@host:owner/repo (repeatable)
        --github-user <USER> Scan every repo of a GitHub user (via gh or curl + git clone)
        --skip-forks         With --github-user: skip forks
        --skip-archived      With --github-user: skip archived repos
        --github-limit <N>   With --github-user: clone at most N repos
        --list-repos         With --github-user: list repos and exit (no scan)
        --clone-dir <DIR>    Scratch dir for clones (default: .tmp/codebase-stats-clones)
        --keep-clones        Keep cloned repos after scanning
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
        roots: Vec::new(),
        github: Vec::new(),
        github_user: None,
        skip_forks: false,
        skip_archived: false,
        github_limit: None,
        clone_dir: None,
        keep_clones: false,
        list_repos: false,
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
            "--github" => cli.github.push(next(&mut i, &inline_val)?),
            "--github-user" => cli.github_user = Some(next(&mut i, &inline_val)?),
            "--skip-forks" => cli.skip_forks = true,
            "--skip-archived" => cli.skip_archived = true,
            "--github-limit" => {
                cli.github_limit = Some(
                    next(&mut i, &inline_val)?
                        .parse()
                        .map_err(|_| "--github-limit expects a number".to_string())?,
                )
            }
            "--list-repos" => cli.list_repos = true,
            "--keep-clones" => cli.keep_clones = true,
            "--clone-dir" => cli.clone_dir = Some(PathBuf::from(next(&mut i, &inline_val)?)),
            _ if flag.starts_with('-') => return Err(format!("unknown option: {flag}")),
            _ => {
                if !seen_root {
                    seen_root = true;
                    cli.root = PathBuf::from(flag);
                }
                cli.roots.push(PathBuf::from(flag));
            }
        }
        i += 1;
    }
    if !cli.github_user.is_some()
        && (cli.skip_forks || cli.skip_archived || cli.github_limit.is_some())
    {
        return Err(
            "--skip-forks/--skip-archived/--github-limit require --github-user".to_string(),
        );
    }
    if cli.list_repos && cli.github_user.is_none() {
        return Err("--list-repos requires --github-user".to_string());
    }
    if cli.roots.is_empty() && cli.github.is_empty() && cli.github_user.is_none() {
        cli.roots.push(cli.root.clone());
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

    if cli.list_repos {
        let user = cli.github_user.clone().unwrap_or_default();
        return match crate::github::list_user_repos(&user) {
            Ok(repos) => {
                for r in repos {
                    println!("{}", r.full_name);
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        };
    }

    for root in &cli.roots {
        if !root.is_dir() {
            eprintln!("error: {} is not a directory", root.display());
            return ExitCode::FAILURE;
        }
    }
    let cfg_root = cli
        .roots
        .first()
        .cloned()
        .unwrap_or_else(|| PathBuf::from("."));
    let cfg = match crate::config::load(cli.config.as_deref(), &cfg_root) {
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

    // Resolve GitHub specs: explicit --github plus whole-user listing.
    let mut specs: Vec<crate::github::RepoSpec> = Vec::new();
    for raw in &cli.github {
        match crate::github::parse_spec(raw) {
            Ok(s) => specs.push(s),
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::from(2);
            }
        }
    }
    if let Some(user) = &cli.github_user {
        match crate::github::list_user_repos(user) {
            Ok(listed) => {
                let mut taken = 0usize;
                for r in listed {
                    if cli.skip_forks && r.is_fork {
                        continue;
                    }
                    if cli.skip_archived && r.is_archived {
                        continue;
                    }
                    if let Some(limit) = cli.github_limit {
                        if taken >= limit {
                            break;
                        }
                    }
                    taken += 1;
                    specs.push(crate::github::RepoSpec {
                        label: r.full_name,
                        clone_url: r.clone_url,
                    });
                }
            }
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::FAILURE;
            }
        }
    }
    let total_inputs = cli.roots.len() + specs.len();
    if total_inputs == 0 {
        eprintln!("error: nothing to scan (no PATH and no GitHub repos)");
        return ExitCode::from(2);
    }
    if baseline_path.is_some() && total_inputs > 1 {
        eprintln!("error: --diff is not supported when scanning multiple repositories/folders");
        return ExitCode::from(2);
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

    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let clone_base = cli
        .clone_dir
        .as_ref()
        .map(|d| {
            if d.is_absolute() {
                d.clone()
            } else {
                cwd.join(d)
            }
        })
        .unwrap_or_else(crate::github::default_clone_dir);

    struct Pending {
        label: String,
        source: String,
        path: PathBuf,
        clone_dest: Option<PathBuf>,
    }
    let mut pending: Vec<Pending> = Vec::new();
    let mut failures: Vec<crate::collect::RepoFailure> = Vec::new();
    let mut used_labels: Vec<String> = Vec::new();
    for root in &cli.roots {
        let label = dedupe_label(&mut used_labels, &label_for_path(root));
        pending.push(Pending {
            label,
            source: root.display().to_string(),
            path: root.clone(),
            clone_dest: None,
        });
    }
    let mut used_dests: Vec<PathBuf> = Vec::new();
    for spec in &specs {
        let base_name = crate::github::clone_dir_name(&spec.label);
        let mut dest = clone_base.join(&base_name);
        let mut n = 2;
        while used_dests.contains(&dest) {
            dest = clone_base.join(format!("{base_name}-{n}"));
            n += 1;
        }
        used_dests.push(dest.clone());
        match crate::github::clone_repo(spec, &dest) {
            Ok(()) => {
                let label = dedupe_label(&mut used_labels, &spec.label);
                pending.push(Pending {
                    label,
                    source: spec.clone_url.clone(),
                    path: dest.clone(),
                    clone_dest: Some(dest),
                });
            }
            Err(e) => failures.push(crate::collect::RepoFailure {
                label: spec.label.clone(),
                source: spec.clone_url.clone(),
                error: e,
            }),
        }
    }
    if pending.is_empty() {
        for f in &failures {
            eprintln!("error: {} ({}): {}", f.label, f.source, f.error);
        }
        return ExitCode::FAILURE;
    }

    let mut opts = cli.opts.clone();
    opts.exclude_paths = cli.exclude_paths.clone();
    if !specs.is_empty() {
        // Clones live under the cwd scratch dir; a "." scan must not
        // swallow them (bare name matches any path component).
        if let Some(name) = clone_base.file_name() {
            opts.exclude_paths.push(name.to_string_lossy().into_owned());
        }
    }
    opts.exclude_languages = cfg.exclude_languages.clone();
    if let Some(p) = &output_path {
        opts.exclude = Some(cwd.join(p));
    }

    if pending.len() == 1 && failures.is_empty() {
        let p = pending.into_iter().next().unwrap();
        let report = crate::collect::scan(&p.path, &opts);
        if let Some(dest) = &p.clone_dest {
            if !cli.keep_clones {
                crate::github::remove_clone(dest);
            }
        }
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
        let code = write_output(&cli, &output_path, &rendered);
        if code != ExitCode::SUCCESS {
            return code;
        }
        if !triggered.is_empty() {
            for t in &triggered {
                eprintln!("fail-on: {t}");
            }
            return ExitCode::FAILURE;
        }
        return ExitCode::SUCCESS;
    }

    let mut repos = Vec::new();
    for p in &pending {
        let report = crate::collect::scan(&p.path, &opts);
        repos.push(crate::collect::RepoScan {
            label: p.label.clone(),
            source: p.source.clone(),
            report,
        });
        if let Some(dest) = &p.clone_dest {
            if !cli.keep_clones {
                crate::github::remove_clone(dest);
            }
        }
    }
    let multi = crate::collect::MultiReport { repos, failures };
    let mut triggered: Vec<String> = Vec::new();
    for repo in &multi.repos {
        let snap = crate::analysis::diff::snapshot(&repo.report, cli.top_n);
        for t in crate::analysis::diff::evaluate_fail_rules(&fail_rules, &snap, None) {
            triggered.push(format!("[{}] {t}", repo.label));
        }
    }
    let rendered = match cli.format {
        Format::Html => report::render_html_multi(&multi, cli.top_n),
        Format::Json => report::render_json_multi(&multi, cli.top_n),
        Format::Text => report::render_text_multi(&multi),
        Format::Markdown => report::render_md_multi(&multi, cli.top_n),
        Format::Csv => report::render_csv_multi(&multi),
        Format::Sarif => report::render_sarif_multi(&multi, cli.top_n),
    };
    let code = write_output(&cli, &output_path, &rendered);
    if code != ExitCode::SUCCESS {
        return code;
    }
    if !triggered.is_empty() {
        for t in &triggered {
            eprintln!("fail-on: {t}");
        }
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn write_output(cli: &Cli, output_path: &Option<PathBuf>, rendered: &str) -> ExitCode {
    match output_path {
        Some(p) => {
            if let Some(parent) = p.parent() {
                if !parent.as_os_str().is_empty() {
                    if let Err(e) = std::fs::create_dir_all(parent) {
                        eprintln!("error: cannot create {}: {e}", parent.display());
                        return ExitCode::FAILURE;
                    }
                }
            }
            if let Err(e) = std::fs::write(p, rendered) {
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
            ExitCode::SUCCESS
        }
        None => {
            print!("{rendered}");
            ExitCode::SUCCESS
        }
    }
}

fn label_for_path(p: &Path) -> String {
    let name = |p: &Path| {
        p.file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .filter(|s| !s.is_empty())
    };
    if let Some(n) = name(p) {
        return n;
    }
    if let Ok(abs) = p.canonicalize() {
        if let Some(n) = name(&abs) {
            return n;
        }
    }
    p.display().to_string()
}

fn dedupe_label(used: &mut Vec<String>, label: &str) -> String {
    if !used.iter().any(|u| u == label) {
        used.push(label.to_string());
        return label.to_string();
    }
    for n in 2.. {
        let cand = format!("{label} ({n})");
        if !used.iter().any(|u| u == &cand) {
            used.push(cand.clone());
            return cand;
        }
    }
    unreachable!()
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
