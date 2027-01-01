//! The version of the code that works the facts out (#1286): the digest of its sources, which is
//! part of the key of the facts stored for a file. A change to any of these files gives a new
//! version, so a stored fact never outlives the code that made it, and no number is bumped by hand.
use ward_analysis_api::application::sha256;

const SOURCES: [&str; 61] = [
    include_str!("asm.rs"),
    include_str!("attribute_names.rs"),
    include_str!("borrows.rs"),
    include_str!("cache.rs"),
    include_str!("code.rs"),
    include_str!("constants.rs"),
    include_str!("copies.rs"),
    include_str!("decision.rs"),
    include_str!("drop_parts.rs"),
    include_str!("eviction.rs"),
    include_str!("expansion.rs"),
    include_str!("expression_types.rs"),
    include_str!("exports.rs"),
    include_str!("gate/borrows.rs"),
    include_str!("gate/boxed.rs"),
    include_str!("gate/deref.rs"),
    include_str!("gate/drain.rs"),
    include_str!("gate/format.rs"),
    include_str!("gate/methods.rs"),
    include_str!("gate/mod.rs"),
    include_str!("gate/msrv.rs"),
    include_str!("gate/owned.rs"),
    include_str!("imports.rs"),
    include_str!("large.rs"),
    include_str!("large/tests.rs"),
    include_str!("weight.rs"),
    include_str!("weight/bound.rs"),
    include_str!("weight/encoded.rs"),
    include_str!("weight/read.rs"),
    include_str!("weight/tests.rs"),
    include_str!("weight/tokens.rs"),
    include_str!("layout.rs"),
    include_str!("roots.rs"),
    include_str!("lines.rs"),
    include_str!("liveness.rs"),
    include_str!("mod.rs"),
    include_str!("queries.rs"),
    include_str!("session.rs"),
    include_str!("stored.rs"),
    include_str!("surface.rs"),
    include_str!("targets.rs"),
    include_str!("tested.rs"),
    include_str!("targets/tests.rs"),
    include_str!("together.rs"),
    include_str!("tests.rs"),
    include_str!("session/tests.rs"),
    include_str!("tools.rs"),
    include_str!("typed.rs"),
    include_str!("typed/batch14.rs"),
    include_str!("typed/bounds.rs"),
    include_str!("typed/call_target.rs"),
    include_str!("typed/dependent.rs"),
    include_str!("typed/expressions.rs"),
    include_str!("typed/pointers.rs"),
    include_str!("typed/spelling.rs"),
    include_str!("uninhabited.rs"),
    include_str!("unsafe_ops.rs"),
    include_str!("usage.rs"),
    include_str!("workspace.rs"),
    include_str!("writers.rs"),
    include_str!("written.rs"),
];

/// The digest of the sources of the facts.
pub(super) fn version() -> String {
    sha256(&SOURCES.concat())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rust_files(folder: &std::path::Path, found: &mut Vec<String>) {
        for entry in std::fs::read_dir(folder).expect("folder").flatten() {
            let path = entry.path();
            if path.is_dir() {
                rust_files(&path, found);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                found.push(std::fs::read_to_string(path).expect("source"));
            }
        }
    }

    /// A file added to the folder without joining the list would let its edits keep stale facts.
    #[test]
    fn every_source_of_the_facts_is_in_the_version() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/infrastructure/facts");
        let mut found = Vec::new();
        rust_files(&folder, &mut found);
        for text in &found {
            assert!(SOURCES.contains(&text.as_str()), "a source of the facts is missing from SOURCES in code.rs");
        }
        assert_eq!(version().len(), 64);
    }
}
