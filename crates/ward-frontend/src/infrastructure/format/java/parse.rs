//! One parsed Java source: its atoms and the tree facts the layout and the safety checks read.

use super::atoms::{self, Atom};
use super::facts::{self, Facts};
use crate::infrastructure::java::JavaFrontend;
use std::collections::HashMap;

pub(super) struct Parsed {
    pub(super) atoms: Vec<Atom>,
    pub(super) facts: Facts,
}

/// Parses `source`, or returns the line of its first syntax error.
pub(super) fn parse(source: &str) -> Result<Parsed, usize> {
    let tree = JavaFrontend::shape_text(source).map_err(|(line, _)| line)?;
    let (atoms, starts) = atoms::of(source, &tree);
    let starts: HashMap<usize, usize> = starts
        .into_iter()
        .enumerate()
        .map(|(index, start)| (start, index))
        .collect();
    let facts = facts::collect(&tree, &starts);
    Ok(Parsed { atoms, facts })
}
