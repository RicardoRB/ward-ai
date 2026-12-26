//! Whether another crate can name a function (#1291): it can when a path of public items and
//! re-exports (`pub use`, glob re-exports) leads to it from the root of its crate. A `pub fn` of a
//! private module that no such path reaches is an item of the crate in practice, which its authors
//! may change as freely as a private one. The answer reads only declarations, modules, visibilities
//! and `use` items, which every file's cache key already carries (`surface.rs`).
use ra_ap_hir::{self as hir, AsAssocItem, Module, ModuleDef, ScopeDef};
use ra_ap_ide_db::RootDatabase;
use std::collections::HashSet;

/// Whether `function`, a free function of a library crate, is named by no public path of its crate.
/// A crate without a dependency has no outside to ask from, so the answer is no.
pub(super) fn hidden_from_other_crates(db: &RootDatabase, function: hir::Function) -> bool {
    if function.as_assoc_item(db).is_some() {
        return false;
    }
    let krate = function.module(db).krate(db);
    let Some(outside) = krate.dependencies(db).into_iter().next().map(|dependency| dependency.krate.root_module(db)) else {
        log::debug!("event=export_check_skipped reason=no-outside-crate");
        return false;
    };
    !reaches(db, krate.root_module(db), outside, function)
}

/// Whether `target` is among the items public from `outside` that `root` leads to.
fn reaches(db: &RootDatabase, root: Module, outside: Module, target: hir::Function) -> bool {
    let mut seen: HashSet<Module> = HashSet::new();
    let mut pending = vec![root];
    while let Some(module) = pending.pop() {
        if !seen.insert(module) {
            continue;
        }
        for (_, item) in module.scope(db, Some(outside)) {
            match item {
                ScopeDef::ModuleDef(ModuleDef::Function(found)) if found == target => return true,
                ScopeDef::ModuleDef(ModuleDef::Module(inner)) => pending.push(inner),
                _ => {}
            }
        }
    }
    false
}
