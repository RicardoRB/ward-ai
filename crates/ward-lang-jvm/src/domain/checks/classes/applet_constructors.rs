//! Applet constructors that need the stub too early.
use crate::domain::checks::node_readers::extended;
use crate::domain::checks::jnodes::kid;
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::Builtin;

const CLASS: &str = "classDeclaration";

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

const NEEDS_STUB: [&str; 4] = [
    "getParameter",
    "getCodeBase",
    "getDocumentBase",
    "getAppletContext",
];

fn needs_stub(call: &SyntaxNode) -> bool {
    kid(call, "identifier").is_some_and(|id| NEEDS_STUB.contains(&text(id).as_str()))
}

/// A call in an applet constructor that needs the applet stub, which is not set yet.
pub fn applet_constructor() -> FindBoxed {
    let applet = pattern("^(?:java\\.applet\\.|javax\\.swing\\.)?J?Applet$");
    Box::new(move |root, _| {
        visits(root, &|k| k == CLASS)
            .into_iter()
            .filter(|v| extended(v.node).is_some_and(|name| applet.is_match(&name)))
            .flat_map(|v| {
                all_descendants(v.node)
                    .into_iter()
                    .filter(|n| n.kind == members::CONSTRUCTOR)
                    .collect::<Vec<_>>()
            })
            .flat_map(all_descendants)
            .filter(|n| n.kind == "methodCall" && needs_stub(n))
            .map(|call| Hit::at(call.span))
            .collect()
    })
}
