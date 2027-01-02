//! The trailing comma of an enum.
use crate::domain::checks::node_readers::only;
use crate::domain::checks::finder_checks::{Find, Hit};

/// A comma written directly in an enum declaration, which is the trailing one.
pub const NO_ENUM_TRAILING_COMMA: Find = |root, _| {
    only("enumDeclaration", root)
        .into_iter()
        .flat_map(|declaration| declaration.children.iter())
        .filter(|child| child.kind == "','")
        .map(|child| Hit::at(child.span))
        .collect()
};
