//! Type declarations at the top of a file and sealed types.
use crate::domain::checks::node_readers::only;
use crate::domain::checks::jsyntax::{
    name_of, top_level, type_modifiers, types,
};
use crate::domain::checks::finder_checks::{Find, Hit};
use ward_analysis_engine::domain::check::text;

/// A type declaration in `package-info.java`.
pub const PACKAGE_INFO_TYPES: Find = |root, unit| {
    if !unit.path().ends_with("package-info.java") {
        return Vec::new();
    }
    only("typeDeclaration", root)
        .into_iter()
        .map(|node| Hit::at(node.span))
        .collect()
};

/// Every top-level type after the first.
pub const ONE_TOP_LEVEL_CLASS: Find = |root, _| {
    let declared: Vec<_> = types(root).into_iter().filter(top_level).collect();
    // The public type names the file, so it is the one that stays.
    let stays = declared
        .iter()
        .position(|visit| type_modifiers(visit).iter().any(|m| m == "public"))
        .unwrap_or(0);
    declared
        .iter()
        .enumerate()
        .filter(|(index, _)| *index != stays)
        .map(|(_, visit)| Hit::with(visit.node.span, name_of(visit.node)))
        .collect()
};

/// A sealed type that lists no permitted subtypes.
pub const SEALED_SHOULD_HAVE_PERMITS_LIST: Find = |root, _| {
    types(root)
        .into_iter()
        .filter(|visit| {
            type_modifiers(visit).iter().any(|m| m == "sealed")
                && !visit.node.children.iter().any(|c| text(c) == "permits")
        })
        .map(|visit| Hit::with(visit.node.span, name_of(visit.node)))
        .collect()
};
