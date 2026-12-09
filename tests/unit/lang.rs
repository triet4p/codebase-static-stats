use codebase_stats::lang::detect;
use std::path::Path;

#[test]
fn detects_by_extension_case_insensitively() {
    assert_eq!(detect(Path::new("a/b/Main.RS")).name, "Rust");
    assert_eq!(detect(Path::new("x.test.tsx")).name, "TypeScript");
    assert_eq!(detect(Path::new("noext.bin")).name, "Other");
}

#[test]
fn special_filenames_win() {
    assert_eq!(detect(Path::new("Dockerfile")).name, "Dockerfile");
    assert_eq!(detect(Path::new("dir/Makefile")).name, "Makefile");
    assert_eq!(detect(Path::new("CMakeLists.txt")).name, "CMake");
    assert_eq!(detect(Path::new("Cargo.lock")).name, "Lockfile");
}
