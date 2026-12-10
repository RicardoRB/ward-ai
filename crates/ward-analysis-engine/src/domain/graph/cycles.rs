//! Import cycles: the strongly connected components of the slices of a dependency graph, each with
//! the shortest ring through its first slice and the edge that witnesses every step.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use ward_analysis_api::domain::ir::DependencyEdge;

const MIN_CYCLE_SLICES: usize = 2;

type Successors = BTreeMap<String, BTreeSet<String>>;
type Witnesses = BTreeMap<String, BTreeMap<String, DependencyEdge>>;

/// A ring of slices that depend on each other, ending where it starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cycle {
    /// The slices of the ring; the last is the first again.
    pub slices: Vec<String>,
    /// The edge that makes each step of the ring.
    pub edges: Vec<DependencyEdge>,
}

/// The cycles among `edges`, one for each strongly connected component of two or more slices.
/// `slice_of` names the slice of a file, or none when the file belongs to none.
#[must_use]
pub fn find_cycles(
    edges: &[DependencyEdge],
    slice_of: impl Fn(&str) -> Option<String>,
) -> Vec<Cycle> {
    let witnesses = witnesses(edges, &slice_of);
    let successors = successors(&witnesses);
    components(&successors)
        .into_iter()
        .filter(|component| component.len() >= MIN_CYCLE_SLICES)
        .filter_map(|component| cycle(&component[0], &successors, &witnesses))
        .collect()
}

fn witnesses(edges: &[DependencyEdge], slice_of: &impl Fn(&str) -> Option<String>) -> Witnesses {
    let mut witnesses = Witnesses::new();
    for edge in edges {
        let (Some(from), Some(to)) = (slice_of(&edge.from), slice_of(&edge.to)) else {
            continue;
        };
        if from != to {
            witnesses
                .entry(from)
                .or_default()
                .entry(to)
                .or_insert_with(|| edge.clone());
        }
    }
    witnesses
}

fn successors(witnesses: &Witnesses) -> Successors {
    let mut successors = Successors::new();
    for (from, targets) in witnesses {
        successors
            .entry(from.clone())
            .or_default()
            .extend(targets.keys().cloned());
        for to in targets.keys() {
            successors.entry(to.clone()).or_default();
        }
    }
    successors
}

fn cycle(start: &str, successors: &Successors, witnesses: &Witnesses) -> Option<Cycle> {
    let mut ring = shortest_cycle(start, successors)?;
    ring.push(start.to_owned());
    let edges = ring
        .windows(2)
        .map(|step| witnesses.get(&step[0])?.get(&step[1]).cloned())
        .collect::<Option<Vec<_>>>()?;
    Some(Cycle { slices: ring, edges })
}

fn shortest_cycle(start: &str, successors: &Successors) -> Option<Vec<String>> {
    let mut parent: HashMap<&str, &str> = HashMap::new();
    let mut seen: HashSet<&str> = HashSet::from([start]);
    let mut queue: VecDeque<&str> = VecDeque::from([start]);
    while let Some(node) = queue.pop_front() {
        for next in successors.get(node)? {
            if next == start {
                return Some(path_to(node, start, &parent));
            }
            if seen.insert(next) && in_component(next, start, successors) {
                parent.insert(next, node);
                queue.push_back(next);
            }
        }
    }
    None
}

fn in_component(node: &str, start: &str, successors: &Successors) -> bool {
    reaches(node, start, successors) && reaches(start, node, successors)
}

fn path_to(node: &str, start: &str, parent: &HashMap<&str, &str>) -> Vec<String> {
    let mut path = vec![node.to_owned()];
    let mut current = node;
    while current != start {
        match parent.get(current) {
            Some(previous) => current = previous,
            None => break,
        }
        path.push(current.to_owned());
    }
    path.reverse();
    path
}

fn reaches(from: &str, target: &str, successors: &Successors) -> bool {
    let mut seen: HashSet<&str> = HashSet::from([from]);
    let mut queue: VecDeque<&str> = VecDeque::from([from]);
    while let Some(node) = queue.pop_front() {
        if node == target {
            return true;
        }
        for next in successors.get(node).into_iter().flatten() {
            if seen.insert(next) {
                queue.push_back(next);
            }
        }
    }
    false
}

/// Tarjan's algorithm without recursion; each component is sorted.
fn components(successors: &Successors) -> Vec<Vec<String>> {
    let mut tarjan = Tarjan::default();
    for node in successors.keys() {
        if !tarjan.index.contains_key(node.as_str()) {
            tarjan.visit(node, successors);
        }
    }
    tarjan.components
}

#[derive(Default)]
struct Tarjan<'a> {
    index: HashMap<&'a str, usize>,
    low_link: HashMap<&'a str, usize>,
    on_stack: HashSet<&'a str>,
    stack: Vec<&'a str>,
    components: Vec<Vec<String>>,
    counter: usize,
}

impl<'a> Tarjan<'a> {
    fn visit(&mut self, root: &'a str, successors: &'a Successors) {
        let mut calls: Vec<(&'a str, std::collections::btree_set::Iter<'a, String>)> = Vec::new();
        self.open(root);
        calls.push((root, successors[root].iter()));
        while let Some((node, left)) = calls.last_mut() {
            let node = *node;
            if let Some(next) = left.next() {
                self.follow(&mut calls, node, next, successors);
            } else {
                calls.pop();
                self.finish(node);
                if let Some((parent, _)) = calls.last() {
                    let low = self.low_link[node].min(self.low_link[parent]);
                    self.low_link.insert(parent, low);
                }
            }
        }
    }

    fn follow(
        &mut self,
        calls: &mut Vec<(&'a str, std::collections::btree_set::Iter<'a, String>)>,
        node: &'a str,
        next: &'a str,
        successors: &'a Successors,
    ) {
        if let Some(&seen) = self.index.get(next) {
            if self.on_stack.contains(next) {
                let low = self.low_link[node].min(seen);
                self.low_link.insert(node, low);
            }
        } else {
            self.open(next);
            calls.push((next, successors[next].iter()));
        }
    }

    fn open(&mut self, node: &'a str) {
        self.index.insert(node, self.counter);
        self.low_link.insert(node, self.counter);
        self.counter += 1;
        self.stack.push(node);
        self.on_stack.insert(node);
    }

    fn finish(&mut self, node: &'a str) {
        if self.low_link[node] != self.index[node] {
            return;
        }
        let mut component = Vec::new();
        while let Some(member) = self.stack.pop() {
            self.on_stack.remove(member);
            component.push(member.to_owned());
            if member == node {
                break;
            }
        }
        component.sort();
        self.components.push(component);
    }
}
