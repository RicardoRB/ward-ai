//! Reaching definitions of one graph: for each read, the writes of the variable that may have run
//! last, and which writes a later write hides.

use live::Live;
use std::collections::{BTreeMap, HashMap};
use std::ops::Range;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{
    AccessKind, BasicBlock, ControlFlowGraph, Span, VariableAccess,
};

mod live;
#[cfg(test)]
mod tests;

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

/// The definitions that reach each access of a graph.
///
/// Each write is held once, in `definitions`. The writes of one variable have slots next to each
/// other, so the set that reaches an access is one bit for each write of its variable, and accesses
/// that the same writes reach, one after the other, share it. A set costs at most an eighth of a byte
/// for each write of the variable, not a copy of each write that is in it.
#[derive(Debug, Clone)]
pub struct ReachingDefinitions {
    definitions: Vec<AccessSite>,
    uses: Vec<AccessSite>,
    slots: Slots,
    reaching: BTreeMap<(usize, usize), Reached>,
    overwritten: DefinitionSet,
}

/// The writes of one variable that reach one access, bit 0 for the first write of the variable.
#[derive(Debug, Clone)]
struct Reached {
    variable: usize,
    bits: Arc<[u64]>,
}

/// Some writes of a graph, the bits of each variable in the order of its writes.
#[derive(Debug, Clone, Default)]
pub struct DefinitionSet(Vec<Vec<u64>>);

impl DefinitionSet {
    fn of(variables: usize) -> Self {
        Self(vec![Vec::new(); variables])
    }

    fn holds(&self, write: Place) -> bool {
        self.0
            .get(write.variable)
            .and_then(|words| words.get(write.nth / 64))
            .is_some_and(|word| word >> (write.nth % 64) & 1 == 1)
    }

    fn remove(&mut self, write: Place) {
        if let Some(word) = self.0[write.variable].get_mut(write.nth / 64) {
            *word &= !(1 << (write.nth % 64));
        }
    }

    fn add_all(&mut self, reached: &Reached) {
        let words = &mut self.0[reached.variable];
        words.resize(words.len().max(reached.bits.len()), 0);
        for (own, more) in words.iter_mut().zip(reached.bits.iter()) {
            *own |= more;
        }
    }

    /// Adds the writes that `write` hides: the ones that reach it, itself apart.
    fn add_hidden(&mut self, reached: &Reached, write: Place) {
        let held = self.holds(write);
        self.add_all(reached);
        if !held {
            self.remove(write);
        }
    }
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
        let (definitions, slots, numbers) = Slots::of(graph);
        let mut sweep = Sweep {
            clean_replaces,
            slots: &slots,
            numbers: &numbers,
            latest: vec![Arc::from([]); slots.variables.len()],
            uses: Vec::new(),
            reaching: BTreeMap::new(),
            overwritten: DefinitionSet::of(slots.variables.len()),
            next: 0,
        };
        let entries = entry_states(graph, &slots, &definitions);
        for (block, entry) in graph.blocks().iter().zip(entries) {
            sweep.block(block, entry);
        }
        let Sweep { uses, reaching, overwritten, .. } = sweep;
        Self {
            definitions,
            uses,
            slots,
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

    /// The reads of the block `block`, in order.
    #[must_use]
    pub fn uses_in(&self, block: usize) -> &[AccessSite] {
        let start = self.uses.partition_point(|site| site.block < block);
        let end = self.uses.partition_point(|site| site.block <= block);
        &self.uses[start..end]
    }

    /// The writes that may reach `site`, in block order.
    pub fn reaching(&self, site: &AccessSite) -> impl Iterator<Item = &AccessSite> {
        self.reaching
            .get(&site.key())
            .into_iter()
            .flat_map(move |reached| self.writes_of(reached))
    }

    fn writes_of<'a>(&'a self, reached: &'a Reached) -> impl Iterator<Item = &'a AccessSite> {
        let first = self.slots.variables[reached.variable].start;
        ones(&reached.bits).map(move |nth| &self.definitions[self.slots.definition_at[first + nth]])
    }

    /// The writes that reach any of `sites`, found without a step for each write of each site.
    #[must_use]
    pub fn reaching_any<'a>(&self, sites: impl IntoIterator<Item = &'a AccessSite>) -> DefinitionSet {
        let mut found = DefinitionSet::of(self.slots.variables.len());
        for reached in sites.into_iter().filter_map(|site| self.reaching.get(&site.key())) {
            found.add_all(reached);
        }
        found
    }

    /// Whether `set` holds the write `definition`.
    #[must_use]
    pub fn holds(&self, set: &DefinitionSet, definition: &AccessSite) -> bool {
        self.definitions
            .binary_search_by_key(&definition.key(), AccessSite::key)
            .is_ok_and(|number| set.holds(self.slots.places[number]))
    }

    /// Whether a later write hides `definition` on some path.
    #[must_use]
    pub fn overwritten(&self, definition: &AccessSite) -> bool {
        self.holds(&self.overwritten, definition)
    }
}

/// The numbers of the bits that are set in `words`, ascending.
fn ones(words: &[u64]) -> impl Iterator<Item = usize> + '_ {
    words.iter().enumerate().flat_map(|(at, word)| {
        std::iter::successors(Some(*word), |rest| Some(rest & rest.wrapping_sub(1)))
            .take_while(|rest| *rest != 0)
            .map(move |rest| at * 64 + rest.trailing_zeros() as usize)
    })
}

/// The variable of a write, and which of its writes it is.
#[derive(Debug, Clone, Copy)]
struct Place {
    variable: usize,
    nth: usize,
}

/// Where each write is in the sets: the writes of one variable have slots next to each other, in
/// block order, so what concerns one variable concerns one run of bits.
#[derive(Debug, Clone)]
struct Slots {
    /// The place of each definition.
    places: Vec<Place>,
    /// The slots of each variable.
    variables: Vec<Range<usize>>,
    /// The definition of each slot.
    definition_at: Vec<usize>,
}

type Variable<'g> = (&'g str, Span);
type Numbers<'g> = HashMap<Variable<'g>, usize>;

fn variable_of(access: &VariableAccess) -> Variable<'_> {
    (access.name.as_str(), access.declaration)
}

impl Slots {
    /// The writes of `graph` in block order, their slots and the number of each written variable.
    fn of(graph: &ControlFlowGraph) -> (Vec<AccessSite>, Self, Numbers<'_>) {
        let mut numbers = Numbers::new();
        let mut definitions = Vec::new();
        let mut places = Vec::new();
        let mut counts = Vec::new();
        for block in graph.blocks() {
            for (index, access) in block.accesses.iter().enumerate().filter(|(_, a)| is_write(a)) {
                let variable = *numbers.entry(variable_of(access)).or_insert(counts.len());
                if variable == counts.len() {
                    counts.push(0);
                }
                places.push(Place { variable, nth: counts[variable] });
                counts[variable] += 1;
                definitions.push(site_of(block, index, access));
            }
        }
        let variables = runs(&counts);
        let mut definition_at = vec![0; places.len()];
        for (number, place) in places.iter().enumerate() {
            definition_at[variables[place.variable].start + place.nth] = number;
        }
        (definitions, Self { places, variables, definition_at }, numbers)
    }

    fn slot(&self, number: usize) -> usize {
        let place = self.places[number];
        self.variables[place.variable].start + place.nth
    }
}

/// One run of slots after the other, of the lengths `counts`.
fn runs(counts: &[usize]) -> Vec<Range<usize>> {
    let mut end = 0;
    counts
        .iter()
        .map(|count| {
            end += count;
            end - count..end
        })
        .collect()
}

fn site_of(block: &BasicBlock, index: usize, access: &VariableAccess) -> AccessSite {
    AccessSite {
        block: block.id,
        index,
        access: access.clone(),
    }
}

/// The walk over the accesses of each block that records what reaches them.
struct Sweep<'a> {
    clean_replaces: bool,
    slots: &'a Slots,
    numbers: &'a Numbers<'a>,
    /// The set recorded last for each variable.
    latest: Vec<Arc<[u64]>>,
    uses: Vec<AccessSite>,
    reaching: BTreeMap<(usize, usize), Reached>,
    overwritten: DefinitionSet,
    /// The number of the next write: the walk meets them in the order of the definitions.
    next: usize,
}

impl Sweep<'_> {
    fn block(&mut self, block: &BasicBlock, mut current: Live) {
        for (index, access) in block.accesses.iter().enumerate() {
            if is_write(access) {
                self.write(block, index, &mut current);
            } else if is_read(access) {
                self.read(block, index, &current);
            }
        }
    }

    fn write(&mut self, block: &BasicBlock, index: usize, current: &mut Live) {
        let place = self.slots.places[self.next];
        let slot = self.slots.slot(self.next);
        self.next += 1;
        let narrowing = narrows(&block.accesses, index);
        let access = &block.accesses[index];
        if let Some(before) = self.record((block.id, index), place.variable, current) {
            // A write that a read of the same span follows only narrows the value a guard
            // proved; it hides no earlier write from the code. A declaration that a loop
            // runs again binds a new variable, so it hides none either.
            if !narrowing && access.span != access.declaration {
                self.overwritten.add_hidden(&before, place);
            }
        }
        if self.clean_replaces || !narrowing {
            current.clear(&self.slots.variables[place.variable]);
        }
        current.add(slot);
    }

    fn read(&mut self, block: &BasicBlock, index: usize, current: &Live) {
        let access = &block.accesses[index];
        if let Some(variable) = self.numbers.get(&variable_of(access)) {
            self.record((block.id, index), *variable, current);
        }
        self.uses.push(site_of(block, index, access));
    }

    /// Records the writes of `variable` in `current` as what reaches the access `key`.
    fn record(&mut self, key: (usize, usize), variable: usize, current: &Live) -> Option<Reached> {
        let bits = current.extract(&self.slots.variables[variable]);
        if bits.is_empty() {
            return None;
        }
        if *self.latest[variable] != *bits {
            self.latest[variable] = bits.into();
        }
        let reached = Reached { variable, bits: Arc::clone(&self.latest[variable]) };
        self.reaching.insert(key, reached.clone());
        Some(reached)
    }
}

/// Whether the write at `position` is a clean write: the read that follows it names the same
/// variable at the same span, as no source write does.
fn narrows(accesses: &[VariableAccess], position: usize) -> bool {
    let write = &accesses[position];
    accesses.get(position + 1).is_some_and(|next| {
        next.kind == AccessKind::Read && next.span == write.span && next.declaration == write.declaration
    })
}

fn is_write(access: &VariableAccess) -> bool {
    matches!(access.kind, AccessKind::Write | AccessKind::Parameter)
}

fn is_read(access: &VariableAccess) -> bool {
    matches!(access.kind, AccessKind::Read | AccessKind::Capture)
}


fn entry_states(graph: &ControlFlowGraph, slots: &Slots, definitions: &[AccessSite]) -> Vec<Live> {
    let count = graph.blocks().len();
    let mut predecessors: Vec<Vec<usize>> = vec![Vec::new(); count];
    for block in graph.blocks() {
        for edge in &block.successors {
            predecessors[edge.target].push(block.id);
        }
    }
    let last = last_of_blocks(count, slots, definitions);
    let mut entries = vec![Live::of(definitions.len()); count];
    let mut outs = entries.clone();
    let mut changed = true;
    while changed {
        changed = false;
        for id in graph.blocks().iter().map(|block| block.id) {
            // the sets only grow from one round to the next
            for pred in &predecessors[id] {
                entries[id].add_all(&outs[*pred]);
            }
            let result = transfer(&entries[id], &last[id], slots);
            if result != outs[id] {
                outs[id] = result;
                changed = true;
            }
        }
    }
    entries
}

/// For each block, the number of the last write of each variable that it writes.
fn last_of_blocks(blocks: usize, slots: &Slots, definitions: &[AccessSite]) -> Vec<Vec<usize>> {
    let mut last = vec![Vec::new(); blocks];
    let mut seen: Vec<Option<usize>> = vec![None; slots.variables.len()];
    for (number, site) in definitions.iter().enumerate().rev() {
        let variable = slots.places[number].variable;
        if seen[variable] != Some(site.block) {
            seen[variable] = Some(site.block);
            last[site.block].push(number);
        }
    }
    last
}

fn transfer(entry: &Live, last: &[usize], slots: &Slots) -> Live {
    let mut result = entry.clone();
    for number in last {
        result.clear(&slots.variables[slots.places[*number].variable]);
        result.add(slots.slot(*number));
    }
    result
}
