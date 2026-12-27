//! What each file of a graph reaches, computed for all files at once: the strongly connected
//! components of the graph, which reach the same files, each get one bit set, joined from those of
//! the components it has edges to.

use super::bits::Bits;

/// The files each file reaches through `next`, directly or through others, and not itself.
pub(super) fn reach_of(next: &[Vec<u32>]) -> Vec<Bits> {
    let mut walk = Walk::new(next.len());
    (0..next.len()).for_each(|file| walk.from(file, next));
    let mut reach: Vec<Bits> = walk.component.iter().map(|component| walk.reached[*component].clone()).collect();
    reach.iter_mut().zip(0_u32..).for_each(|(found, file)| found.remove(file));
    reach
}

const UNSEEN: usize = usize::MAX;

/// Tarjan's walk, with its own stack because the chains of a project are deep. Components finish
/// after every component they reach.
struct Walk {
    /// The order in which each file was first seen.
    order: Vec<usize>,
    /// The earliest file, by that order, that each file leads back to.
    low: Vec<usize>,
    /// The component of each file that has one.
    component: Vec<usize>,
    /// The files seen whose component is not finished.
    open: Vec<usize>,
    /// What the files of each finished component reach, its own files included.
    reached: Vec<Bits>,
    seen: usize,
}

impl Walk {
    fn new(len: usize) -> Self {
        Self { order: vec![UNSEEN; len], low: vec![UNSEEN; len], component: vec![UNSEEN; len], open: Vec::new(), reached: Vec::new(), seen: 0 }
    }

    fn enter(&mut self, file: usize) {
        self.order[file] = self.seen;
        self.low[file] = self.seen;
        self.seen += 1;
        self.open.push(file);
    }

    fn from(&mut self, root: usize, next: &[Vec<u32>]) {
        if self.order[root] != UNSEEN {
            return;
        }
        self.enter(root);
        // Each file of the path from `root`, with how many of its edges were followed.
        let mut path = vec![(root, 0)];
        while let Some((file, followed)) = path.last_mut() {
            let file = *file;
            if let Some(&other) = next[file].get(*followed) {
                *followed += 1;
                let other = other as usize;
                if self.order[other] == UNSEEN {
                    self.enter(other);
                    path.push((other, 0));
                } else if self.component[other] == UNSEEN {
                    self.low[file] = self.low[file].min(self.order[other]);
                }
                continue;
            }
            path.pop();
            if let Some(&(parent, _)) = path.last() {
                self.low[parent] = self.low[parent].min(self.low[file]);
            }
            if self.low[file] == self.order[file] {
                self.finish(file, next);
            }
        }
    }

    /// Makes a component of `first` and the files seen after it, which reaches them and what the
    /// components they have edges to reach.
    fn finish(&mut self, first: usize, next: &[Vec<u32>]) {
        let number = self.reached.len();
        let at = self.open.iter().rposition(|file| *file == first).unwrap_or(0);
        let members = self.open.split_off(at);
        members.iter().for_each(|member| self.component[*member] = number);
        let mut found = Bits::new(next.len());
        for &member in &members {
            found.insert(member as u32);
            for &other in &next[member] {
                let component = self.component[other as usize];
                if component != number {
                    found.union(&self.reached[component]);
                }
            }
        }
        self.reached.push(found);
    }
}

#[cfg(test)]
mod tests;
