//! Reaching definitions of one graph: for each read, the writes of the variable that may have run
//! last, and which writes a later write hides.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use ward_analysis_api::domain::ir::{
    AccessKind, BasicBlock, ControlFlowGraph, Span, VariableAccess,
};

/// One variable access of a graph: the block it is in, its place among the accesses of that block
/// and the access itself.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AccessSite {
    /// The id of the block.
    pub block: usize,
    /// The index among the accesses of the block.
    pub index: usize,
    /// The access.
    pub access: VariableAccess,
}

impl AccessSite {
    /// The place that tells two sites of one graph apart.
    #[must_use]
    pub const fn key(&self) -> (usize, usize) {
        (self.block, self.index)
    }
}

type Variable = (String, Span);

/// The definitions that reach each access of a graph.
#[derive(Debug, Clone)]
pub struct ReachingDefinitions {
    definitions: Vec<AccessSite>,
    uses: Vec<AccessSite>,
    reaching: BTreeMap<(usize, usize), Vec<AccessSite>>,
    overwritten: BTreeSet<(usize, usize)>,
}

impl ReachingDefinitions {
    /// The reaching definitions of `graph`; a clean write replaces the value it narrows.
    #[must_use]
    pub fn of(graph: &ControlFlowGraph) -> Self {
        Self::build(graph, true)
    }

    /// The reaching definitions of `graph` as the code observes them: a clean write narrows a
    /// value a guard proved, so the earlier writes still reach the reads that follow it.
    #[must_use]
    pub fn observed(graph: &ControlFlowGraph) -> Self {
        Self::build(graph, false)
    }

    fn build(graph: &ControlFlowGraph, clean_replaces: bool) -> Self {
        let writes = Writes::of(graph);
        let entries = entry_states(graph, &writes);
        let mut uses = Vec::new();
        let mut reaching = BTreeMap::new();
        let mut overwritten = BTreeSet::new();
        for block in graph.blocks() {
            let mut current = entries[block.id].clone();
            let block_sites = sites(block);
            for (position, site) in block_sites.iter().enumerate() {
                let site = site.clone();
                if is_write(&site.access) {
                    let before = writes.reaching(&current, &site);
                    // A write that a read of the same span follows only narrows the value a guard
                    // proved; it hides no earlier write from the code. A declaration that a loop
                    // runs again binds a new variable, so it hides none either.
                    if !narrows(&block_sites, position) && site.access.span != site.access.declaration {
                        overwritten.extend(
                            before
                                .iter()
                                .filter(|earlier| earlier.key() != site.key())
                                .map(AccessSite::key),
                        );
                    }
                    reaching.insert(site.key(), before);
                    if clean_replaces || !narrows(&block_sites, position) {
                        writes.apply(&mut current, &site);
                    } else {
                        writes.add(&mut current, &site);
                    }
                } else if is_read(&site.access) {
                    reaching.insert(site.key(), writes.reaching(&current, &site));
                    uses.push(site);
                }
            }
        }
        Self {
            definitions: writes.sites,
            uses,
            reaching,
            overwritten,
        }
    }

    /// Every write of the graph, in block order.
    #[must_use]
    pub fn definitions(&self) -> &[AccessSite] {
        &self.definitions
    }

    /// Every read of the graph, in block order.
    #[must_use]
    pub fn uses(&self) -> &[AccessSite] {
        &self.uses
    }

    /// The writes that may reach `site`, in block order.
    #[must_use]
    pub fn reaching(&self, site: &AccessSite) -> &[AccessSite] {
        self.reaching.get(&site.key()).map_or(&[], Vec::as_slice)
    }

    /// Whether a later write hides `definition` on some path.
    #[must_use]
    pub fn overwritten(&self, definition: &AccessSite) -> bool {
        self.overwritten.contains(&definition.key())
    }
}

fn sites(block: &BasicBlock) -> Vec<AccessSite> {
    block
        .accesses
        .iter()
        .enumerate()
        .map(|(index, access)| AccessSite {
            block: block.id,
            index,
            access: access.clone(),
        })
        .collect()
}

/// Whether the write at `position` is a clean write: the read that follows it names the same
/// variable at the same span, as no source write does.
fn narrows(block: &[AccessSite], position: usize) -> bool {
    let write = &block[position].access;
    block.get(position + 1).is_some_and(|next| {
        next.access.kind == AccessKind::Read
            && next.access.span == write.span
            && next.access.declaration == write.declaration
    })
}

fn is_write(access: &VariableAccess) -> bool {
    matches!(access.kind, AccessKind::Write | AccessKind::Parameter)
}

fn is_read(access: &VariableAccess) -> bool {
    matches!(access.kind, AccessKind::Read | AccessKind::Capture)
}

/// A set of write numbers, one bit each. A large method has thousands of writes and blocks, and each
/// block holds two of these sets.
#[derive(Clone, PartialEq, Eq)]
struct Live(Vec<u64>);

impl Live {
    fn of(writes: usize) -> Self {
        Self(vec![0; writes.div_ceil(64)])
    }

    fn holds(&self, number: usize) -> bool {
        self.0[number / 64] >> (number % 64) & 1 == 1
    }

    fn add(&mut self, number: usize) {
        self.0[number / 64] |= 1 << (number % 64);
    }

    fn remove(&mut self, number: usize) {
        self.0[number / 64] &= !(1 << (number % 64));
    }

    fn add_all(&mut self, other: &Self) {
        for (own, more) in self.0.iter_mut().zip(&other.0) {
            *own |= more;
        }
    }
}

/// The writes of a graph, numbered, and the numbers of the writes of each variable, ascending.
struct Writes {
    sites: Vec<AccessSite>,
    of_variable: HashMap<Variable, Vec<usize>>,
    numbers: BTreeMap<(usize, usize), usize>,
}

fn variable_of(access: &VariableAccess) -> Variable {
    (access.name.clone(), access.declaration)
}

impl Writes {
    fn of(graph: &ControlFlowGraph) -> Self {
        let mut writes = Self {
            sites: Vec::new(),
            of_variable: HashMap::new(),
            numbers: BTreeMap::new(),
        };
        for block in graph.blocks() {
            for site in sites(block).into_iter().filter(|s| is_write(&s.access)) {
                let number = writes.sites.len();
                writes.numbers.insert(site.key(), number);
                writes
                    .of_variable
                    .entry(variable_of(&site.access))
                    .or_default()
                    .push(number);
                writes.sites.push(site);
            }
        }
        writes
    }

    /// The writes of the variable that `site` names.
    fn same(&self, site: &AccessSite) -> &[usize] {
        self.of_variable.get(&variable_of(&site.access)).map_or(&[], Vec::as_slice)
    }

    fn apply(&self, current: &mut Live, site: &AccessSite) {
        for number in self.same(site) {
            current.remove(*number);
        }
        self.add(current, site);
    }

    fn add(&self, current: &mut Live, site: &AccessSite) {
        if let Some(number) = self.numbers.get(&site.key()) {
            current.add(*number);
        }
    }

    fn reaching(&self, current: &Live, site: &AccessSite) -> Vec<AccessSite> {
        self.same(site)
            .iter()
            .filter(|number| current.holds(**number))
            .map(|number| self.sites[*number].clone())
            .collect()
    }

    /// For each block, the last write of each variable it writes, with all writes of that variable.
    fn last_of_blocks(&self, blocks: usize) -> Vec<Vec<(usize, &[usize])>> {
        let mut last = vec![Vec::new(); blocks];
        for same in self.of_variable.values() {
            for (at, number) in same.iter().enumerate() {
                let block = self.sites[*number].block;
                if same.get(at + 1).is_none_or(|next| self.sites[*next].block != block) {
                    last[block].push((*number, same.as_slice()));
                }
            }
        }
        last
    }
}

fn entry_states(graph: &ControlFlowGraph, writes: &Writes) -> Vec<Live> {
    let count = graph.blocks().len();
    let mut predecessors: Vec<Vec<usize>> = vec![Vec::new(); count];
    for block in graph.blocks() {
        for edge in &block.successors {
            predecessors[edge.target].push(block.id);
        }
    }
    let last = writes.last_of_blocks(count);
    let mut entries = vec![Live::of(writes.sites.len()); count];
    let mut outs = entries.clone();
    let mut changed = true;
    while changed {
        changed = false;
        for id in graph.blocks().iter().map(|block| block.id) {
            // the sets only grow from one round to the next
            for pred in &predecessors[id] {
                entries[id].add_all(&outs[*pred]);
            }
            let result = transfer(&entries[id], &last[id]);
            if result != outs[id] {
                outs[id] = result;
                changed = true;
            }
        }
    }
    entries
}

fn transfer(entry: &Live, last: &[(usize, &[usize])]) -> Live {
    let mut result = entry.clone();
    for (number, same) in last {
        for other in *same {
            result.remove(*other);
        }
        result.add(*number);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::{FlowEdge, FlowEdgeKind};

    fn at(line: usize) -> Span {
        Span::new(line, 1, line, 2, line * 10, line * 10 + 1).expect("span")
    }

    fn access(name: &str, kind: AccessKind, line: usize) -> VariableAccess {
        VariableAccess { name: name.to_owned(), kind, span: at(line), declaration: Span::NOWHERE }
    }

    fn block(id: usize, successors: &[usize], accesses: Vec<VariableAccess>) -> BasicBlock {
        let successors =
            successors.iter().map(|target| FlowEdge { target: *target, kind: FlowEdgeKind::Normal }).collect();
        BasicBlock { accesses, ..BasicBlock::plain(id, Vec::new(), successors) }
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
        let graph = ControlFlowGraph::new("m", at(1), blocks, 0, 1).expect("graph");
        let reaching = ReachingDefinitions::of(&graph);
        let lines = |n: usize| -> Vec<usize> {
            reaching.reaching(&reaching.uses()[n]).iter().map(|site| site.access.span.start_line()).collect()
        };
        assert_eq!((lines(0), lines(70), lines(99)), (vec![1], vec![71], vec![100, 400]));
        assert!(reaching.overwritten(&reaching.definitions()[99]));
        assert!(!reaching.overwritten(&reaching.definitions()[0]));
    }
}
