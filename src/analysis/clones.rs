//! Clone detection over normalized lines: 5-line shingles hashed with
//! FNV-1a, candidate pairs from an inverted index, containment as the
//! similarity score.

use crate::collect::FileStat;
use std::collections::HashMap;

pub const SHINGLE_LINES: usize = 5;
/// Minimum shared shingles for a pair to be reported.
pub const MIN_SHARED: u32 = 2;
/// Minimum containment (shared / smaller set) to be reported.
pub const MIN_CONTAINMENT: f64 = 0.10;
/// Shingles present in more files than this are ignored for pairing,
/// bounding candidate generation on generated/boilerplate-heavy trees.
pub const MAX_POSTING: usize = 256;

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Sorted, de-duplicated shingle hashes for normalized lines.
pub fn shingles(norm_lines: &[String]) -> Vec<u64> {
    if norm_lines.len() < SHINGLE_LINES {
        return Vec::new();
    }
    let mut v: Vec<u64> = norm_lines
        .windows(SHINGLE_LINES)
        .map(|w| fnv1a(w.join("\n").as_bytes()))
        .collect();
    v.sort_unstable();
    v.dedup();
    v
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClonePair {
    pub file_a: String,
    pub file_b: String,
    pub shared_shingles: u32,
    /// shared / min(|A|, |B|) as a percentage (0-100, one decimal handled by reports).
    pub containment_pct: f64,
    /// Estimated duplicated lines: shared shingles + window overlap.
    pub est_lines: u32,
}

pub fn clone_pairs(files: &[FileStat], top_n: usize) -> Vec<ClonePair> {
    clone_pairs_with(files, top_n, |f| &f.clone_shingles)
}

/// Type-2 pairs: same engine over identifier/literal-normalized
/// shingles, so renamed copies match. Pairs may overlap type-1 pairs;
/// reports usually show only pairs not already found exactly.
pub fn clone_pairs_type2(files: &[FileStat], top_n: usize) -> Vec<ClonePair> {
    clone_pairs_with(files, top_n, |f| &f.clone_shingles_type2)
}

fn clone_pairs_with(
    files: &[FileStat],
    top_n: usize,
    get_shingles: fn(&FileStat) -> &Vec<u64>,
) -> Vec<ClonePair> {
    let mut index: HashMap<u64, Vec<u32>> = HashMap::new();
    for (i, f) in files.iter().enumerate() {
        for &h in get_shingles(f) {
            index.entry(h).or_default().push(i as u32);
        }
    }
    let mut counts: HashMap<(u32, u32), u32> = HashMap::new();
    for posting in index.values() {
        if posting.len() < 2 || posting.len() > MAX_POSTING {
            continue;
        }
        for a in 0..posting.len() {
            for b in (a + 1)..posting.len() {
                *counts.entry((posting[a], posting[b])).or_default() += 1;
            }
        }
    }

    let mut pairs: Vec<ClonePair> = Vec::new();
    for ((i, j), shared) in counts {
        if shared < MIN_SHARED {
            continue;
        }
        let (fa, fb) = (&files[i as usize], &files[j as usize]);
        let min_set = (get_shingles(fa).len().min(get_shingles(fb).len())) as f64;
        if min_set == 0.0 {
            continue;
        }
        let containment = shared as f64 / min_set;
        if containment < MIN_CONTAINMENT {
            continue;
        }
        let est = (shared + SHINGLE_LINES as u32 - 1).min(fa.clone_lines.min(fb.clone_lines));
        pairs.push(ClonePair {
            file_a: fa.rel_path.clone(),
            file_b: fb.rel_path.clone(),
            shared_shingles: shared,
            containment_pct: containment * 100.0,
            est_lines: est,
        });
    }
    pairs.sort_by_key(|p| std::cmp::Reverse(p.shared_shingles));
    pairs.truncate(top_n);
    pairs
}
