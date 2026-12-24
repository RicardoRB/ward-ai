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

/// The writes of a graph, numbered, and the numbers of the writes of each variable.
struct Writes {
    sites: Vec<AccessSite>,
    of_variable: HashMap<Variable, BTreeSet<usize>>,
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
                    .insert(number);
                writes.sites.push(site);
            }
        }
        writes
    }

    fn apply(&self, current: &mut BTreeSet<usize>, site: &AccessSite) {
        if let Some(same) = self.of_variable.get(&variable_of(&site.access)) {
            current.retain(|number| !same.contains(number));
        }
        self.add(current, site);
    }

    fn add(&self, current: &mut BTreeSet<usize>, site: &AccessSite) {
        if let Some(number) = self.numbers.get(&site.key()) {
            current.insert(*number);
        }
    }

    fn reaching(&self, current: &BTreeSet<usize>, site: &AccessSite) -> Vec<AccessSite> {
        self.of_variable
            .get(&variable_of(&site.access))
            .map(|same| {
                current
                    .iter()
                    .filter(|number| same.contains(number))
                    .map(|number| self.sites[*number].clone())
                    .collect()
            })
            .unwrap_or_default()
    }
}

fn entry_states(graph: &ControlFlowGraph, writes: &Writes) -> Vec<BTreeSet<usize>> {
    let count = graph.blocks().len();
    let mut predecessors: Vec<Vec<usize>> = vec![Vec::new(); count];
    for block in graph.blocks() {
        for edge in &block.successors {
            predecessors[edge.target].push(block.id);
        }
    }
    let mut entries = vec![BTreeSet::new(); count];
    let mut outs = vec![BTreeSet::new(); count];
    let mut changed = true;
    while changed {
        changed = false;
        for block in graph.blocks() {
            let id = block.id;
            entries[id] = predecessors[id]
                .iter()
                .flat_map(|pred| outs[*pred].iter().copied())
                .collect();
            let result = transfer(block, &entries[id], writes);
            if result != outs[id] {
                outs[id] = result;
                changed = true;
            }
        }
    }
    entries
}

fn transfer(block: &BasicBlock, entry: &BTreeSet<usize>, writes: &Writes) -> BTreeSet<usize> {
    let mut result = entry.clone();
    for site in sites(block).iter().filter(|s| is_write(&s.access)) {
        writes.apply(&mut result, site);
    }
    result
}
