//! Reports one SpotBugs `NP` or `RCN` null pattern from a data-flow over the control-flow graph of
//! each body in the file. A variable whose value the analysis does not know is never reported. The
//! rules of all patterns share one analysis of the file.

mod backward;
mod doomed;
pub(crate) mod events;
mod operands;
mod report;
pub(crate) mod scope;
pub(crate) mod solved;
mod states;
pub(crate) mod syntax;
mod window;

use crate::domain::checks::unit_graphs;
use crate::domain::checks::unit_pattern::{UnitPattern, UnitPatternCheck};
use solved::NullSolved;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{ControlFlowGraph, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{UnitViews, text};
use ward_analysis_engine::domain::rule::FactNeed;

/// The patterns the check can report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pattern {
    /// A variable that is null on every path is dereferenced.
    AlwaysNull,
    /// A variable that is null on an exception path is dereferenced.
    AlwaysNullException,
    /// `close()` is called on a variable that is null.
    ClosingNull,
    /// A parameter marked possibly null is dereferenced without a check.
    ArgumentMightBeNull,
    /// Null is passed for a parameter that is annotated never to be null.
    NonnullParamViolation,
    /// A null that is certain to reach a parameter that must not be null.
    NullParamDeref,
    /// Null is passed to a parameter that a non-virtual callee dereferences.
    NullParamDerefNonvirtual,
    /// Null is passed to a parameter that every possible callee dereferences.
    NullParamDerefAllTargetsDangerous,
    /// Null is stored into a field annotated never to be null.
    StoreIntoNonnullField,
    /// Null is returned from a method annotated never to return null.
    NonnullReturnViolation,
    /// A null on some path is certain to be dereferenced at one place.
    NullOnSomePath,
    /// The same, in code that only an exception reaches.
    NullOnSomePathException,
    /// A null on some path is certain to be dereferenced, at one of several places.
    GuaranteedDeref,
    /// The same, in code that only an exception reaches.
    GuaranteedDerefOnExceptionPath,
    /// A value is compared with null after it was dereferenced.
    WouldHaveBeenNpe,
    /// A null on some path is certain to be dereferenced, after many null tests before its source.
    NullOnSomePathMightBeInfeasible,
}

const PATTERNS: [(&str, Pattern); 16] = [
    ("always_null", Pattern::AlwaysNull),
    ("always_null_exception", Pattern::AlwaysNullException),
    ("closing_null", Pattern::ClosingNull),
    ("argument_might_be_null", Pattern::ArgumentMightBeNull),
    ("nonnull_param_violation", Pattern::NonnullParamViolation),
    ("null_param_deref", Pattern::NullParamDeref),
    (
        "null_param_deref_nonvirtual",
        Pattern::NullParamDerefNonvirtual,
    ),
    (
        "null_param_deref_all_targets_dangerous",
        Pattern::NullParamDerefAllTargetsDangerous,
    ),
    ("store_into_nonnull_field", Pattern::StoreIntoNonnullField),
    ("nonnull_return_violation", Pattern::NonnullReturnViolation),
    ("null_on_some_path", Pattern::NullOnSomePath),
    (
        "null_on_some_path_exception",
        Pattern::NullOnSomePathException,
    ),
    ("guaranteed_deref", Pattern::GuaranteedDeref),
    (
        "guaranteed_deref_on_exception_path",
        Pattern::GuaranteedDerefOnExceptionPath,
    ),
    ("would_have_been_npe", Pattern::WouldHaveBeenNpe),
    (
        "null_on_some_path_might_be_infeasible",
        Pattern::NullOnSomePathMightBeInfeasible,
    ),
];

impl Pattern {
    /// The pattern a rule's `mode` names, read like the Java enum: case and `-` or `_` ignored.
    #[must_use]
    pub fn named(mode: &str) -> Option<Self> {
        let wanted = mode.replace('-', "_").to_lowercase();
        PATTERNS
            .iter()
            .find(|(name, _)| *name == wanted)
            .map(|(_, pattern)| *pattern)
    }
}

/// One finding: what was found, where, and where the null comes from when known.
#[derive(Debug, Clone)]
struct Finding {
    pattern: Pattern,
    at: Span,
    sources: Vec<Span>,
}

impl Finding {
    const fn at(pattern: Pattern, at: Span) -> Self {
        Self {
            pattern,
            at,
            sources: Vec::new(),
        }
    }
}

/// The check: the findings of one pattern.
pub type NullDataflowCheck = UnitPatternCheck<Pattern>;

impl UnitPattern for Pattern {
    fn needs() -> FactNeed {
        FactNeed::of(&["expression"], &[FactKind::Call])
    }

    fn found_in(root: &SyntaxNode, unit: &SourceUnit, types: &UnitTypeFacts, views: &UnitViews) -> Vec<(Self, Span)> {
        let found = analyse(root, &unit_graphs::of(root, unit, views), types);
        found.into_iter().map(|finding| (finding.pattern, finding.at)).collect()
    }
}

/// The findings of `root`, the tree whose bodies have `graphs`.
fn analyse(root: &SyntaxNode, graphs: &[ControlFlowGraph], types: &UnitTypeFacts) -> Vec<Finding> {
    let scope = scope::NullScope::of(root);
    let solved: Vec<NullSolved<'_>> = graphs
        .iter()
        .map(|graph| NullSolved::of(graph, &scope, types))
        .collect();
    let callees = callees(&solved);
    let report = report::NullReport::new(types, &scope, &callees);
    let mut found = Vec::new();
    for body in &solved {
        found.extend(report.direct(body));
        found.extend(doomed::of(body));
    }
    let caught = catches(root);
    found
        .into_iter()
        .filter(|finding| !within(&caught, finding.at))
        .map(|finding| window::refine(root, finding))
        .collect()
}

fn within(caught: &BTreeSet<Span>, at: Span) -> bool {
    caught.iter().any(|span| {
        at.start_offset() >= span.start_offset() && at.end_offset() <= span.end_offset()
    })
}

/// The parameters that each method dereferences on every path, by method key.
fn callees(solved: &[NullSolved<'_>]) -> BTreeMap<String, BTreeSet<usize>> {
    let mut out = BTreeMap::new();
    for body in solved {
        let name = body.graph.graph.body();
        if body.method.is_some()
            && let Some(hash) = name.find('#')
        {
            out.insert(format!("{}{}", body.type_name, &name[hash..]), derefs(body));
        }
    }
    out
}

fn derefs(body: &NullSolved<'_>) -> BTreeSet<usize> {
    let fact = body.backward.in_fact(body.graph.graph.entry());
    solved::parameters(body.graph.graph)
        .iter()
        .enumerate()
        .filter(|(_, access)| !fact.everything && fact.has(access.declaration))
        .map(|(index, _)| index)
        .collect()
}

/// The spans of the try blocks of `root` that catch `NullPointerException`, where a null
/// dereference is expected and handled.
fn catches(root: &SyntaxNode) -> BTreeSet<Span> {
    syntax::descendants(root)
        .into_iter()
        .filter(|node| {
            node.children
                .first()
                .is_some_and(|first| text(first) == "try")
        })
        .filter(|node| catches_null(node))
        .filter_map(|node| syntax::first(node, "block").map(|block| block.span))
        .collect()
}

fn catches_null(attempt: &SyntaxNode) -> bool {
    syntax::descendants(attempt)
        .into_iter()
        .filter(|node| node.kind == "catchClause")
        .any(|node| text(node).contains("NullPointerException"))
}
