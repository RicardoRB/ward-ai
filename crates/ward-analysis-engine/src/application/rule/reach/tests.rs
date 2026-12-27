use super::*;
use std::collections::VecDeque;

/// The walk from one file that the closures were made with before: the files it reaches through
/// `next`.
fn reached(file: u32, next: &[Vec<u32>]) -> Bits {
    let mut seen = Bits::new(next.len());
    let mut pending: Vec<u32> = next[file as usize].clone();
    while let Some(other) = pending.pop() {
        if other != file && seen.insert(other) {
            pending.extend(&next[other as usize]);
        }
    }
    seen
}

/// The walk from one file that the closures were made with before: what `file` reaches, and the
/// `declared` subtypes of it and of anything in the set, with what those reach.
fn closure_of(file: u32, reach: &[Bits], declared: &[Vec<u32>]) -> Bits {
    let mut seen = reach[file as usize].clone();
    let mut pending: VecDeque<u32> = seen.ids().into();
    pending.push_back(file);
    while let Some(current) = pending.pop_front() {
        for subtype in &declared[current as usize] {
            if *subtype != file && seen.insert(*subtype) {
                pending.push_back(*subtype);
                for other in reach[*subtype as usize].ids() {
                    if other != file && seen.insert(other) {
                        pending.push_back(other);
                    }
                }
            }
        }
    }
    seen
}

struct Random(u64);

impl Random {
    fn below(&mut self, bound: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % bound
    }

    /// Edges between `files` files, self edges, cycles and files without any among them.
    fn edges(&mut self, files: u64, count: u64) -> Vec<Vec<u32>> {
        let mut next = vec![Vec::new(); files as usize];
        for _ in 0..count {
            let (from, to) = (self.below(files), self.below(files));
            next[from as usize].push(to as u32);
        }
        next
    }
}

fn ids(sets: &[Bits]) -> Vec<Vec<u32>> {
    sets.iter().map(Bits::ids).collect()
}

#[test]
fn the_reach_of_the_joined_graph_is_the_closure_of_a_walk_from_each_file() {
    let mut random = Random(1406);
    for case in 0..400 {
        let files = 1 + random.below(90);
        let (imports, subtypes) = (random.below(files * 2), random.below(files));
        let (next, declared) = (random.edges(files, imports), random.edges(files, subtypes));
        let walked: Vec<Bits> = (0..files as u32).map(|file| reached(file, &next)).collect();
        let closure: Vec<Bits> = (0..files as u32).map(|file| closure_of(file, &walked, &declared)).collect();
        let joined: Vec<Vec<u32>> = next.iter().zip(&declared).map(|(a, b)| a.iter().chain(b).copied().collect()).collect();
        assert_eq!(ids(&reach_of(&next)), ids(&walked), "case {case}: {next:?}");
        assert_eq!(ids(&reach_of(&joined)), ids(&closure), "case {case}: {next:?} {declared:?}");
    }
}

#[test]
fn a_chain_far_deeper_than_the_stack_and_a_long_cycle_are_walked() {
    let files = 20_000_u32;
    let chain: Vec<Vec<u32>> = (0..files).map(|file| if file + 1 < files { vec![file + 1] } else { vec![] }).collect();
    assert_eq!(reach_of(&chain)[0].ids().len(), files as usize - 1);
    let cycle: Vec<Vec<u32>> = (0..files).map(|file| vec![(file + 1) % files]).collect();
    let reach = reach_of(&cycle);
    assert_eq!(reach[7].ids().len(), files as usize - 1);
    assert!(!reach[7].ids().contains(&7), "a file is not in its own set");
}
