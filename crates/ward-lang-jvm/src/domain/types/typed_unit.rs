//! A unit that was typed, kept with what its facts were read into while its rules ask about it.
use super::jtype::JType;
use super::enclosing::Enclosing;
use super::typer::Typer;
use std::collections::HashMap;
use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher, Hash};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread::ThreadId;
use ward_analysis_api::domain::ir::SourceUnit;
use ward_analysis_api::domain::types::TypeMembers;

/// Values computed once for each key.
pub(super) struct Remembered<K, V>(Mutex<HashMap<K, V>>);

impl<K, V> Default for Remembered<K, V> {
    fn default() -> Self {
        Self(Mutex::default())
    }
}

impl<K: Eq + Hash + Clone, V: Clone> Remembered<K, V> {
    /// The value of `key`, that of an earlier call or what `compute` gives.
    pub(super) fn get(&self, key: &K, compute: impl FnOnce() -> V) -> V {
        let known = self.0.lock().unwrap_or_else(PoisonError::into_inner).get(key).cloned();
        known.unwrap_or_else(|| {
            let fresh = compute();
            self.0.lock().unwrap_or_else(PoisonError::into_inner).insert(key.clone(), fresh.clone());
            fresh
        })
    }
}

/// The typed unit and what reading its facts found out, which every answer about it shares.
pub(super) struct TypedUnit {
    pub typer: Typer,
    /// The members of each class asked for so far, by name: every expression of one type reads
    /// the same members, so they are collected once for the unit, not once per span.
    pub members: Remembered<String, Arc<TypeMembers>>,
    /// The members of each type with arguments and of each array asked for so far, which hold a
    /// copy of the members of the class.
    pub generic_members: Remembered<JType, Option<Arc<TypeMembers>>>,
    /// The typed expressions by place, for the spans that are no expression themselves.
    pub around: OnceLock<Enclosing>,
}

impl TypedUnit {
    pub(super) fn new(typer: Typer) -> Self {
        Self { typer, members: Remembered::default(), generic_members: Remembered::default(), around: OnceLock::new() }
    }
}

/// The unit each thread asked about last: the rules of a file ask for it one after the other, and
/// a file is not asked about again once its thread moves on, so one unit per thread is kept.
pub(super) struct LastUnit<T>(Mutex<HashMap<ThreadId, Kept<T>>>);

/// What was built for a unit, with the path and the hash of the text that name the unit.
struct Kept<T> {
    path: String,
    text: u64,
    built: Arc<T>,
}

impl<T> Default for LastUnit<T> {
    fn default() -> Self {
        Self(Mutex::default())
    }
}

impl<T> LastUnit<T> {
    /// What `build` gives for `unit`, kept from the last call when this thread asked about it last.
    pub(super) fn of(&self, unit: &SourceUnit, build: impl FnOnce() -> T) -> Arc<T> {
        let text = BuildHasherDefault::<DefaultHasher>::default().hash_one(unit.text());
        let thread = std::thread::current().id();
        let last = self.0.lock().unwrap_or_else(PoisonError::into_inner).remove(&thread);
        let kept = match last {
            Some(kept) if kept.text == text && kept.path == unit.path() => kept,
            // The unit before is dropped first, so the two are never held together.
            before => {
                drop(before);
                Kept { path: unit.path().to_owned(), text, built: Arc::new(build()) }
            }
        };
        let built = Arc::clone(&kept.built);
        self.0.lock().unwrap_or_else(PoisonError::into_inner).insert(thread, kept);
        built
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use ward_analysis_api::domain::ir::AnalysisLanguage;

    fn unit(path: &str, text: &str) -> SourceUnit {
        SourceUnit::new(path, AnalysisLanguage::Java, text).expect("unit")
    }

    #[test]
    fn a_unit_is_built_once_while_its_thread_asks_about_it_and_dropped_after() {
        let built = Cell::new(0);
        let last = LastUnit::default();
        let ask = |path: &str, text: &str| {
            last.of(&unit(path, text), || {
                built.set(built.get() + 1);
                path.to_owned()
            })
        };
        let first = ask("A.java", "class A {}");
        assert!(Arc::ptr_eq(&first, &ask("A.java", "class A {}")));
        assert_eq!(built.get(), 1);
        assert_eq!(*ask("B.java", "class B {}"), "B.java");
        assert_eq!(Arc::strong_count(&first), 1, "the unit before is no longer kept");
        ask("B.java", "class B { }");
        assert_eq!(built.get(), 3, "an edited text is another unit");
    }

    #[test]
    fn a_remembered_value_is_computed_once_for_its_key() {
        let values = Remembered::default();
        assert_eq!(values.get(&1, || "one"), "one");
        assert_eq!(values.get(&1, || panic!("computed twice")), "one");
        assert_eq!(values.get(&2, || "two"), "two");
    }
}
