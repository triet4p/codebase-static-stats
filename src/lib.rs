//! codebase-stats library: scanning, aggregation and reporting.
//!
//! The binary in `main.rs` is a thin wrapper over `cli::run`; keeping the
//! logic in the library lets `tests/unit/` mirror each module directly.

pub mod aggregate;
pub mod cli;
pub mod clone;
pub mod format;
pub mod git;
pub mod lang;
pub mod lang_test;
pub mod manifest;
pub mod report;
pub mod scan;
pub mod text;
