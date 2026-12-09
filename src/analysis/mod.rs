//! Static analysis by capability: line metrics, dependency graph and
//! inventory, git history, clone detection, and shared rollups.
//! Source collection lives in `crate::collect`; rendering in `crate::report`.

pub mod aggregate;
pub mod clones;
pub mod diff;
pub mod git;
pub mod imports;
pub mod lines;
pub mod manifest;
pub mod packages;
