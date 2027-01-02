//! `System.console()` compared with `null`.
use crate::domain::checks::node_readers::shadowed;
use crate::domain::tree_shapes::BINARY_PARTS;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_engine::domain::check::{text, visits};

/// A `System.console()` compared with `null`: since JDK 22 a console can exist without a terminal.
pub fn system_console_null() -> FindBoxed {
    Box::new(|root, _| {
        if shadowed(root, "System", "java.lang.System") {
            return Vec::new();
        }
        visits(root, &|k| k == "expression")
            .into_iter()
            .map(|v| v.node)
            .filter(|n| n.children.len() == BINARY_PARTS && matches!(n.children[1].kind.as_str(), "'=='" | "'!='"))
            .filter(|n| {
                let (left, right) = (text(&n.children[0]), text(&n.children[2]));
                (left == "System.console()" && right == "null")
                    || (left == "null" && right == "System.console()")
            })
            .map(|n| Hit::at(n.span))
            .collect()
    })
}
