//! The sets against a direct computation, which holds a copy of each set for each block and access.

use super::*;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{FlowEdge, FlowEdgeKind};

type Key = (usize, usize);

fn at(line: usize) -> Span {
    Span::new(line, 1, line, 2, line * 10, line * 10 + 1).expect("span")
}

fn access(name: &str, kind: AccessKind, line: usize) -> VariableAccess {
    VariableAccess { name: name.into(), kind, span: at(line), declaration: Span::NOWHERE }
}

fn block(id: usize, successors: &[usize], accesses: Vec<VariableAccess>) -> BasicBlock {
    let successors =
        successors.iter().map(|target| FlowEdge { target: *target, kind: FlowEdgeKind::Normal }).collect();
    BasicBlock { accesses, ..BasicBlock::plain(id, Vec::new(), successors) }
}

fn graph(blocks: Vec<BasicBlock>) -> ControlFlowGraph {
    ControlFlowGraph::new("m", at(1), blocks, 0, 1).expect("graph")
}

/// What the direct computation finds.
#[derive(Default)]
struct Direct {
    reaching: BTreeMap<Key, Vec<Key>>,
    overwritten: BTreeSet<Key>,
}

fn variables(graph: &ControlFlowGraph) -> BTreeMap<Key, (String, Span)> {
    let mut found = BTreeMap::new();
    for block in graph.blocks() {
        for (index, a) in block.accesses.iter().enumerate() {
            found.insert((block.id, index), (a.name.to_string(), a.declaration));
        }
    }
    found
}

/// Runs the accesses of `block` over `current`, the writes that are live.
fn run(
    block: &BasicBlock,
    current: &mut BTreeSet<Key>,
    clean_replaces: bool,
    names: &BTreeMap<Key, (String, Span)>,
    found: &mut Direct,
) {
    for (index, a) in block.accesses.iter().enumerate() {
        let key = (block.id, index);
        let same: Vec<Key> = current.iter().copied().filter(|w| names[w] == names[&key]).collect();
        if is_read(a) {
            found.reaching.insert(key, same);
        } else if is_write(a) {
            let narrowing = narrows(&block.accesses, index);
            if !narrowing && a.span != a.declaration {
                found.overwritten.extend(same.iter().copied().filter(|w| *w != key));
            }
            if clean_replaces || !narrowing {
                current.retain(|w| names[w] != names[&key]);
            }
            current.insert(key);
            found.reaching.insert(key, same);
        }
    }
}

fn direct(graph: &ControlFlowGraph, clean_replaces: bool) -> Direct {
    let names = variables(graph);
    let count = graph.blocks().len();
    let mut entries = vec![BTreeSet::new(); count];
    let mut changed = true;
    let mut found = Direct::default();
    while changed {
        changed = false;
        for block in graph.blocks() {
            let mut current = entries[block.id].clone();
            // only the last write of a variable leaves a block, whatever narrows before it
            run_out(block, &mut current, &names);
            for edge in &block.successors {
                let entry: &mut BTreeSet<Key> = &mut entries[edge.target];
                let before = entry.len();
                entry.extend(current.iter().copied());
                changed |= entry.len() != before;
            }
        }
    }
    for block in graph.blocks() {
        run(block, &mut entries[block.id].clone(), clean_replaces, &names, &mut found);
    }
    found
}

fn run_out(block: &BasicBlock, current: &mut BTreeSet<Key>, names: &BTreeMap<Key, (String, Span)>) {
    for (index, _) in block.accesses.iter().enumerate().filter(|(_, a)| is_write(a)) {
        let key = (block.id, index);
        current.retain(|w| names[w] != names[&key]);
        current.insert(key);
    }
}

/// A small generator of numbers that repeats for one seed.
struct Numbers(u64);

impl Numbers {
    fn below(&mut self, bound: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        usize::try_from(self.0 >> 33).expect("fits") % bound
    }
}

/// An access, or a clean write and the read that follows it.
fn random_accesses(numbers: &mut Numbers, names: usize, line: &mut usize) -> Vec<VariableAccess> {
    *line += 1;
    let name = format!("v{}", numbers.below(names));
    let kinds = [AccessKind::Read, AccessKind::Write, AccessKind::Parameter, AccessKind::Capture];
    let mut first = access(&name, kinds[numbers.below(kinds.len())], *line);
    match numbers.below(8) {
        0 => first.declaration = first.span,
        1 => {
            let clean = access(&name, AccessKind::Write, *line);
            return vec![clean, access(&name, AccessKind::Read, *line)];
        }
        _ => {}
    }
    vec![first]
}

/// Blocks with branches and loops over the variables `v0..names`.
fn random_graph(seed: u64, blocks: usize, names: usize, per_block: usize) -> ControlFlowGraph {
    let mut numbers = Numbers(seed);
    let mut line = 1;
    let blocks = (0..blocks)
        .map(|id| {
            let mut successors = vec![(id + 1) % blocks];
            if numbers.below(3) == 0 {
                successors.push(numbers.below(blocks));
            }
            if numbers.below(10) == 0 {
                successors.remove(0);
            }
            let accesses = (0..numbers.below(per_block))
                .flat_map(|_| random_accesses(&mut numbers, names, &mut line))
                .collect();
            block(id, &successors, accesses)
        })
        .collect();
    graph(blocks)
}

fn agree(graph: &ControlFlowGraph, solved: &ReachingDefinitions, expected: &Direct) {
    let writes: Vec<&AccessSite> = solved.definitions().iter().collect();
    for site in writes.iter().copied().chain(solved.uses()) {
        let got: Vec<Key> = solved.reaching(site).map(AccessSite::key).collect();
        assert_eq!(got, expected.reaching[&site.key()], "{graph:?} {site:?}");
    }
    for write in &writes {
        assert_eq!(solved.overwritten(write), expected.overwritten.contains(&write.key()), "{graph:?} {write:?}");
    }
    let some: Vec<&AccessSite> = solved.uses().iter().step_by(3).collect();
    let set = solved.reaching_any(some.iter().copied());
    for write in writes {
        let held = some.iter().any(|site| expected.reaching[&site.key()].contains(&write.key()));
        assert_eq!(solved.holds(&set, write), held, "{graph:?} {write:?}");
    }
    let by_block: Vec<&AccessSite> = graph.blocks().iter().flat_map(|b| solved.uses_in(b.id)).collect();
    assert_eq!(by_block, solved.uses().iter().collect::<Vec<_>>());
}

#[test]
fn the_sets_are_those_of_a_direct_computation_on_many_graphs() {
    // many small graphs, then some with more writes of one variable than a word or a chunk holds
    let small = (0..3000).map(|seed| random_graph(seed, 2 + usize::try_from(seed % 7).expect("small"), 3, 6));
    let large = (0..12).map(|seed| random_graph(seed, 500, 1 + usize::try_from(seed % 4).expect("small"), 9));
    for graph in small.chain(large) {
        agree(&graph, &ReachingDefinitions::of(&graph), &direct(&graph, true));
        agree(&graph, &ReachingDefinitions::observed(&graph), &direct(&graph, false));
    }
}

/// `v0..v99 = …; while (…) { read v0..v99; v99 = … }`: more writes than one word of bits holds.
#[test]
fn a_loop_gives_each_read_the_writes_of_its_own_variable_alone() {
    let names: Vec<String> = (0..100).map(|n| format!("v{n}")).collect();
    let first = names.iter().enumerate().map(|(n, name)| access(name, AccessKind::Write, n + 1)).collect();
    let mut body: Vec<_> =
        names.iter().enumerate().map(|(n, name)| access(name, AccessKind::Read, n + 200)).collect();
    body.push(access("v99", AccessKind::Write, 400));
    let blocks = vec![block(0, &[2], first), block(1, &[], Vec::new()), block(2, &[2, 1], body)];
    let reaching = ReachingDefinitions::of(&graph(blocks));
    let lines = |n: usize| -> Vec<usize> {
        reaching.reaching(&reaching.uses()[n]).map(|site| site.access.span.start_line()).collect()
    };
    assert_eq!((lines(0), lines(70), lines(99)), (vec![1], vec![71], vec![100, 400]));
    assert!(reaching.overwritten(&reaching.definitions()[99]));
    assert!(!reaching.overwritten(&reaching.definitions()[0]));
}

/// `total = 0; if (…) total = …; …`, each condition reading `total`: every read is reached by one
/// write more than the read before it.
fn conditional_writes(count: usize) -> ControlFlowGraph {
    let mut blocks = vec![
        block(0, &[2], vec![access("total", AccessKind::Write, 1)]),
        block(1, &[], Vec::new()),
    ];
    for n in 0..count {
        let test = 2 + 2 * n;
        let next = if n + 1 == count { 1 } else { test + 2 };
        let read = access("total", AccessKind::Read, 2 * n + 2);
        let write = access("total", AccessKind::Write, 2 * n + 3);
        blocks.push(block(test, &[test + 1, next], vec![read]));
        blocks.push(block(test + 1, &[next], vec![write]));
    }
    graph(blocks)
}

#[test]
fn a_long_chain_of_conditional_writes_stays_small() {
    const COUNT: usize = 4096;
    let graph = conditional_writes(COUNT);
    let reaching = ReachingDefinitions::of(&graph);
    let last = reaching.uses().last().expect("reads");
    assert_eq!(reaching.reaching(last).count(), COUNT);
    let sets: BTreeMap<*const u64, usize> =
        reaching.reaching.values().map(|held| (held.bits.as_ptr(), held.bits.len())).collect();
    // a copy of each write that reaches each read would be COUNT * COUNT / 2 sites
    assert!(sets.values().sum::<usize>() <= COUNT * COUNT / 100);

    let (definitions, slots, _) = Slots::of(&graph);
    let entries = entry_states(&graph, &slots, &definitions);
    let chunks: BTreeSet<_> = entries.iter().flat_map(Live::chunks).collect();
    // not a chunk of its own for each chunk of each block
    assert!(chunks.len() <= 2 * graph.blocks().len(), "{}", chunks.len());
}
