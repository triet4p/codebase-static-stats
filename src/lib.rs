//! codebase-stats library.
//!
//! One crate, grouped by capability: `collect` discovers and reads the
//! tree, `analysis` computes every statistic, `report` renders output,
//! `cli` is the command-line adapter, `main` is a thin entry point.
//! Keeping the logic in the library lets `tests/unit/` mirror modules.

pub mod analysis;
pub mod cli;
pub mod collect;
pub mod config;
pub mod format;
pub mod github;
pub mod languages;
pub mod report;
