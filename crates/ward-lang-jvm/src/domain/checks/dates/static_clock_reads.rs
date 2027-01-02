//! The clock read when a class loads.
use crate::domain::checks::node_readers::shadowed;
use crate::domain::tree_shapes::MEMBER_ACCESS_PARTS;
use crate::domain::checks::jnodes::{
    modifiers, name,
};
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

// ---- time read when a class loads ----

const TIME_TYPES: [&str; 9] = [
    "Instant",
    "LocalDate",
    "LocalDateTime",
    "LocalTime",
    "OffsetDateTime",
    "OffsetTime",
    "ZonedDateTime",
    "Year",
    "YearMonth",
];

fn time_calls<'a>(node: &'a SyntaxNode, root: &SyntaxNode, out: &mut Vec<(&'a SyntaxNode, String)>) {
    for child in &node.children {
        if child.kind == "lambdaExpression" || child.kind == "classCreatorRest" {
            continue;
        }
        if child.kind == "expression"
            && child.children.len() == MEMBER_ACCESS_PARTS
            && child.children[1].kind == "'.'"
            && child.children[2].kind == "methodCall"
        {
            let receiver = text(&child.children[0]);
            let method = name(&child.children[2]);
            let current = receiver == "System"
                && matches!(method.as_str(), "currentTimeMillis" | "nanoTime")
                && !shadowed(root, "System", "java.lang.System");
            let simple = receiver.strip_prefix("java.time.").unwrap_or(&receiver);
            let clock = method == "now"
                && TIME_TYPES.contains(&simple)
                && !shadowed(root, simple, &format!("java.time.{simple}"));
            if current || clock {
                out.push((child, format!("{receiver}.{method}()")));
            }
        }
        time_calls(child, root, out);
    }
}

/// A static field whose initializer reads the clock, so the time is fixed when the class loads.
pub fn time_in_static_initializer() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == members::FIELD) {
            if !modifiers(&visit).iter().any(|m| m == "static") {
                continue;
            }
            let mut found = Vec::new();
            for initializer in all_descendants(visit.node)
                .into_iter()
                .filter(|n| n.kind == "variableInitializer")
            {
                time_calls(initializer, root, &mut found);
            }
            hits.extend(found.into_iter().map(|(call, value)| Hit::with(call.span, value)));
        }
        hits
    })
}
