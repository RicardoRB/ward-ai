//! What is kept for the files asked most recently, so that a large project does not keep it for
//! every file.

use std::collections::{HashMap, VecDeque};

/// How many files are kept. A thread of the run analyses one file and asks for it with every rule
/// before the next one, so the files being analysed are among the latest asked; this is more than
/// the threads of any machine that runs them, with room for a file that others overtake.
pub(super) const KEPT_FILES: usize = 128;

/// The values of the latest files, the least recently used dropped first.
pub(super) struct Recent<T> {
    by_file: HashMap<String, T>,
    /// The paths, the least recently used first.
    order: VecDeque<String>,
}

impl<T> Default for Recent<T> {
    fn default() -> Self {
        Self { by_file: HashMap::new(), order: VecDeque::new() }
    }
}

impl<T: Clone> Recent<T> {
    pub(super) fn get(&mut self, path: &str) -> Option<T> {
        let found = self.by_file.get(path)?.clone();
        self.used(path);
        Some(found)
    }

    pub(super) fn insert(&mut self, path: &str, value: T) {
        if self.by_file.insert(path.to_owned(), value).is_some() {
            self.used(path);
            return;
        }
        self.order.push_back(path.to_owned());
        if self.order.len() > KEPT_FILES
            && let Some(oldest) = self.order.pop_front()
        {
            self.by_file.remove(&oldest);
        }
    }

    fn used(&mut self, path: &str) {
        // A file asked again is most often the latest one.
        if let Some(at) = self.order.iter().rposition(|kept| kept == path)
            && let Some(kept) = self.order.remove(at)
        {
            self.order.push_back(kept);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_least_recently_used_file_leaves_a_full_store_first() {
        let mut recent = Recent::default();
        for file in 0..KEPT_FILES {
            recent.insert(&file.to_string(), file);
        }
        assert_eq!(recent.get("0"), Some(0));
        recent.insert("next", KEPT_FILES);
        recent.insert("next", KEPT_FILES);
        assert_eq!(recent.get("1"), None, "the file used longest ago leaves");
        assert_eq!((recent.get("0"), recent.get("2"), recent.get("next")), (Some(0), Some(2), Some(KEPT_FILES)));
        assert_eq!((recent.by_file.len(), recent.order.len()), (KEPT_FILES, KEPT_FILES));
    }
}
