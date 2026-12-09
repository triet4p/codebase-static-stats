//! code-stats-setup: one-file installer for the code-stats CLI.
//!
//! The real `code-stats.exe` is embedded at compile time from
//! `payload/code-stats.exe` (build the root crate in release mode
//! and copy its binary there first — see AGENTS.md "Git & release").
//! Running setup writes that binary into the install directory
//! (`%LOCALAPPDATA%\Programs\code-stats` by default) and appends the
//! directory to the user's PATH via PowerShell's
//! `[Environment]::SetEnvironmentVariable`, which also broadcasts
//! the change to running shells. No registry APIs, no dependencies.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const PAYLOAD: &[u8] = include_bytes!("../payload/code-stats.exe");
const PAYLOAD_NAME: &str = "code-stats.exe";
const VERSION: &str = env!("CARGO_PKG_VERSION");

const USAGE: &str = "\
code-stats-setup — install code-stats

USAGE:
    code-stats-setup [OPTIONS]

OPTIONS:
    --dir <DIR>   Install directory (default: %LOCALAPPDATA%\\Programs\\code-stats)
    --no-path     Do not modify the user PATH
    -h, --help    Show this help
    -V, --version Show installer version
";

/// Merge `dir` into a `;`-separated PATH value: unchanged when it is
/// already present (case-insensitive, trailing backslash ignored),
/// otherwise appended last. Existing entries (incl. `%VAR%` forms)
/// are preserved verbatim and in order.
pub fn merge_path(current: &str, dir: &str) -> String {
    let norm = |s: &str| s.trim().trim_end_matches('\\').to_ascii_lowercase();
    let target = norm(dir);
    let entries: Vec<&str> = current
        .split(';')
        .filter(|e| !e.trim().is_empty())
        .collect();
    if entries.iter().any(|e| norm(e) == target) {
        return current.to_string();
    }
    if entries.is_empty() {
        return dir.to_string();
    }
    format!("{};{}", current.trim_end_matches(';'), dir)
}

fn default_install_dir() -> PathBuf {
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        if !local.is_empty() {
            return PathBuf::from(local).join("Programs").join("code-stats");
        }
    }
    if let Some(home) = std::env::var_os("USERPROFILE") {
        return PathBuf::from(home)
            .join("AppData")
            .join("Local")
            .join("Programs")
            .join("code-stats");
    }
    PathBuf::from(".").join("code-stats")
}

fn install_payload(dir: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    let dest = dir.join(PAYLOAD_NAME);
    std::fs::write(&dest, PAYLOAD).map_err(|e| {
        format!(
            "cannot write {}: {e} (is code-stats still running from a previous install?)",
            dest.display()
        )
    })?;
    Ok(dest)
}

fn powershell(script: &str) -> Result<String, String> {
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
        .map_err(|e| format!("cannot run powershell.exe: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "powershell failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn add_to_user_path(dir: &Path) -> Result<bool, String> {
    // Returns Ok(true) when PATH was changed, Ok(false) when the
    // directory was already on PATH.
    let current = powershell("[Environment]::GetEnvironmentVariable('Path','User')")?;
    let dir_s = dir.to_string_lossy().into_owned();
    let merged = merge_path(&current, &dir_s);
    if merged == current {
        return Ok(false);
    }
    let escaped = merged.replace('\'', "''");
    powershell(&format!(
        "[Environment]::SetEnvironmentVariable('Path', '{escaped}', 'User')"
    ))?;
    Ok(true)
}

fn run() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut install_dir: Option<PathBuf> = None;
    let mut no_path = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                print!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            "-V" | "--version" => {
                println!("code-stats-setup {VERSION}");
                return ExitCode::SUCCESS;
            }
            "--dir" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    eprintln!("error: --dir expects a value\n\n{USAGE}");
                    return ExitCode::from(2);
                };
                install_dir = Some(PathBuf::from(v));
            }
            "--no-path" => no_path = true,
            other => {
                eprintln!("error: unknown option: {other}\n\n{USAGE}");
                return ExitCode::from(2);
            }
        }
        i += 1;
    }

    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let dir = match install_dir {
        Some(d) if d.is_absolute() => d,
        Some(d) => cwd.join(d),
        None => default_install_dir(),
    };

    let dest = match install_payload(&dir) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    println!("Installed {} -> {}", PAYLOAD_NAME, dest.display());

    if no_path {
        println!("PATH unchanged (--no-path). Run it as: {}", dest.display());
        return ExitCode::SUCCESS;
    }
    match add_to_user_path(&dir) {
        Ok(true) => println!("Added {} to your user PATH.", dir.display()),
        Ok(false) => println!("{} is already on your user PATH.", dir.display()),
        Err(e) => {
            eprintln!("error: {e}");
            eprintln!(
                "Add {} to the PATH environment variable manually, then restart your terminal.",
                dir.display()
            );
            return ExitCode::FAILURE;
        }
    }
    println!("Done. Restart your terminal, then run: code-stats --help");
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    run()
}

#[cfg(test)]
mod tests {
    use super::merge_path;

    fn wp(parts: &[&str]) -> String {
        parts.join("\\")
    }

    #[test]
    fn appends_when_missing() {
        let dir = wp(&["C:", "tools", "code-stats"]);
        assert_eq!(merge_path("", &dir), dir);
        let cur = format!("{};{}", wp(&["C:", "Windows"]), wp(&["C:", "Tools"]));
        assert_eq!(merge_path(&cur, &dir), format!("{cur};{dir}"));
        let x = wp(&["D:", "x"]);
        assert_eq!(
            merge_path(&format!("{};", wp(&["C:", "Tools"])), &x),
            format!("{};{}", wp(&["C:", "Tools"]), x)
        );
    }

    #[test]
    fn unchanged_when_present_case_insensitive() {
        let cur = format!(
            "{};{};{}",
            wp(&["C:", "Windows"]),
            format!("{}\\", wp(&["c:", "TOOLS", "code-stats"])),
            wp(&["D:", "x"])
        );
        assert_eq!(merge_path(&cur, &wp(&["C:", "Tools", "code-stats"])), cur);
        let cur2 = format!("%USERPROFILE%\\bin;{}", wp(&["C:", "code-stats"]));
        assert_eq!(
            merge_path(&cur2, &format!("{}\\", wp(&["c:", "code-stats"]))),
            cur2
        );
    }

    #[test]
    fn preserves_existing_entries_verbatim() {
        let cur = format!("%JAVA_HOME%\\bin;;{};", wp(&["C:", "Tools"]));
        assert_eq!(
            merge_path(&cur, &wp(&["D:", "code-stats"])),
            format!(
                "%JAVA_HOME%\\bin;;{};{}",
                wp(&["C:", "Tools"]),
                wp(&["D:", "code-stats"])
            )
        );
    }
}
