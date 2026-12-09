//! Package assignment and package-level coupling over the resolved
//! internal import edges: intra- vs inter-package edges, per-package
//! Ca/Ce/instability, aggregated package pairs/matrix, and cycles in
//! the package graph.

use crate::analysis::imports::{find_cycles_in, ResolvedEdge};
use crate::collect::FileStat;
use std::collections::{HashMap, HashSet};

/// Manifests that mark a package root directory.
pub const PACKAGE_MANIFESTS: [&str; 4] = ["Cargo.toml", "package.json", "go.mod", "pyproject.toml"];

fn manifest_dirs(files: &[FileStat]) -> Vec<String> {
    let mut dirs = Vec::new();
    for f in files {
        let name = f.rel_path.rsplit('/').next().unwrap_or("");
        if PACKAGE_MANIFESTS.contains(&name) {
            dirs.push(match f.rel_path.rfind('/') {
                Some(pos) => f.rel_path[..pos].to_string(),
                None => String::new(),
            });
        }
    }
    dirs
}

fn package_for(rel_path: &str, dirs: &[String]) -> String {
    let mut best: Option<&str> = None;
    for dir in dirs {
        let qualifies = dir.is_empty() || rel_path.starts_with(&format!("{dir}/"));
        if qualifies && best.map(|b| dir.len() > b.len()).unwrap_or(true) {
            best = Some(dir);
        }
    }
    match best {
        Some(dir) if !dir.is_empty() => dir.to_string(),
        Some(_) => "(root)".to_string(),
        None => match rel_path.find('/') {
            Some(pos) => rel_path[..pos].to_string(),
            None => "(root)".to_string(),
        },
    }
}

/// Package (module root) owning a file: the nearest ancestor directory
/// containing a package manifest among the scanned files; otherwise the
/// top-level directory, or `(root)` for files at the scanned root.
pub fn package_of(rel_path: &str, files: &[FileStat]) -> String {
    package_for(rel_path, &manifest_dirs(files))
}

#[derive(Debug, Default, Clone)]
pub struct PackageSummary {
    pub name: String,
    pub files: u32,
    /// Internal edges whose both ends are in this package.
    pub intra: u32,
    /// Internal edges from this package to another package.
    pub inter_out: u32,
    /// Internal edges from another package into this package.
    pub inter_in: u32,
    /// Distinct other packages depending on this package.
    pub ca: u32,
    /// Distinct other packages this package depends on.
    pub ce: u32,
}

impl PackageSummary {
    /// Ce / (Ca + Ce): 0 = depended on by many, depends on none;
    /// 1 = depends on many, nothing depends on it.
    pub fn instability(&self) -> f64 {
        let denom = (self.ca + self.ce) as f64;
        if denom == 0.0 {
            0.0
        } else {
            self.ce as f64 / denom
        }
    }
}

#[derive(Debug, Default)]
pub struct PackageGraph {
    pub intra_edges: usize,
    pub inter_edges: usize,
    pub packages: Vec<PackageSummary>,
    /// Aggregated (from_package, to_package, count) for every package
    /// pair including the diagonal (intra-package), sorted by names.
    pub package_matrix: Vec<(String, String, u32)>,
    pub package_cycles: Vec<Vec<String>>,
}

/// Aggregate resolved internal edges at package level.
pub fn compute(files: &[FileStat], internal: &[ResolvedEdge]) -> PackageGraph {
    let mut out = PackageGraph::default();
    let dirs = manifest_dirs(files);
    let package_by_file: HashMap<&str, String> = files
        .iter()
        .map(|f| (f.rel_path.as_str(), package_for(&f.rel_path, &dirs)))
        .collect();
    let mut file_counts: HashMap<String, u32> = HashMap::new();
    for pkg in package_by_file.values() {
        *file_counts.entry(pkg.clone()).or_default() += 1;
    }
    let mut pair_counts: HashMap<(String, String), u32> = HashMap::new();
    let mut pkg_edges: Vec<ResolvedEdge> = Vec::new();
    for e in internal {
        let from_pkg = package_by_file
            .get(e.from.as_str())
            .cloned()
            .unwrap_or_else(|| "(root)".to_string());
        let to_pkg = package_by_file
            .get(e.to.as_str())
            .cloned()
            .unwrap_or_else(|| "(root)".to_string());
        *pair_counts
            .entry((from_pkg.clone(), to_pkg.clone()))
            .or_default() += 1;
        if from_pkg == to_pkg {
            out.intra_edges += 1;
        } else {
            out.inter_edges += 1;
            pkg_edges.push(ResolvedEdge {
                from: from_pkg,
                to: to_pkg,
                spec: e.spec.clone(),
            });
        }
    }
    let mut out_sets: HashMap<String, HashSet<String>> = HashMap::new();
    let mut in_sets: HashMap<String, HashSet<String>> = HashMap::new();
    for (a, b) in pair_counts.keys() {
        if a != b {
            out_sets.entry(a.clone()).or_default().insert(b.clone());
            in_sets.entry(b.clone()).or_default().insert(a.clone());
        }
    }
    let mut names: Vec<String> = file_counts.keys().cloned().collect();
    names.sort();
    for name in &names {
        let intra = pair_counts
            .get(&(name.clone(), name.clone()))
            .copied()
            .unwrap_or(0);
        let inter_out: u32 = pair_counts
            .iter()
            .filter(|((a, _), _)| a == name)
            .map(|(_, c)| *c)
            .sum::<u32>()
            - intra;
        let inter_in: u32 = pair_counts
            .iter()
            .filter(|((_, b), _)| b == name)
            .map(|(_, c)| *c)
            .sum::<u32>()
            - intra;
        out.packages.push(PackageSummary {
            name: name.clone(),
            files: file_counts[name],
            intra,
            inter_out,
            inter_in,
            ca: in_sets.get(name).map(|s| s.len() as u32).unwrap_or(0),
            ce: out_sets.get(name).map(|s| s.len() as u32).unwrap_or(0),
        });
    }
    out.packages.sort_by(|a, b| {
        (b.inter_out + b.inter_in)
            .cmp(&(a.inter_out + a.inter_in))
            .then_with(|| a.name.cmp(&b.name))
    });
    out.package_matrix = pair_counts
        .into_iter()
        .map(|((a, b), c)| (a, b, c))
        .collect();
    out.package_matrix
        .sort_by(|x, y| x.0.cmp(&y.0).then_with(|| x.1.cmp(&y.1)));
    out.package_cycles = find_cycles_in(&names, &pkg_edges);
    out
}
