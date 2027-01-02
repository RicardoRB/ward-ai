//! The length of anonymous classes.
use crate::domain::checks::node_readers::{only};
use crate::domain::checks::finder_checks::{FindBoxed, Hit};

/// An anonymous class body longer than `max` lines.
pub fn anonymous_lines(max: usize) -> FindBoxed {
    Box::new(move |root, _| {
        only("classCreatorRest", root)
            .into_iter()
            .flat_map(|creation| creation.children.iter())
            .filter(|child| child.kind == "classBody")
            .filter_map(|body| {
                let lines = body.span.end_line() - body.span.start_line() + 1;
                (lines > max).then(|| Hit::with(body.span, lines.to_string()))
            })
            .collect()
    })
}
