//! A `switch` without a `default` clause, reported when its cases are known to leave a value of
//! its subject out. A subject of a finite type (literals, `boolean`, an enum, `typeof x`) that the
//! cases cover needs no `default`: the compiler checks the cases and a `default` would be
//! unreachable. An open type (`string`, `number`, an object) is never covered by cases. A subject
//! whose type is unknown says nothing, so TypeScript stays silent on it; a JavaScript value has no
//! declared type, so it is open unless the file itself shows a covered finite set.

mod domain;
mod labels;
mod guards;
mod narrowing;

use crate::domain::checks::TYPED_NODES;
use crate::domain::checks::scoped::support::sort_by_start;
use crate::domain::checks::written::Written;
use crate::domain::checks::written::syntax::{child, joined, unwrap};
use domain::{Domain, Types};
use narrowing::{Asked, Narrowing};
use std::cell::OnceCell;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::scope::ScopeKind;
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{RuleCheck, ScopeView, UnitViews, leaf_text, leaves, visits};
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};

const EXPRESSION: &str = "singleExpression";
/// The nodes that start a body whose earlier statements may narrow a value of it.
const BODIES: [&str; 3] = ["functionDeclaration", "generatorFunctionDeclaration", "classElement"];

/// The check with the message of each finding.
#[derive(Debug, Clone)]
pub struct SwitchDefaultCheck {
    message: String,
    typed: bool,
}

impl SwitchDefaultCheck {
    /// The TypeScript check, which reads the type facts.
    #[must_use]
    pub const fn typed(message: String) -> Self {
        Self { message, typed: true }
    }

    /// The JavaScript check, which reads only what the file says.
    #[must_use]
    pub const fn untyped(message: String) -> Self {
        Self { message, typed: false }
    }
}

impl RuleCheck for SwitchDefaultCheck {
    /// Finds nothing: the check reads the scopes of the unit.
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn needs(&self) -> FactNeed {
        if self.typed {
            FactNeed::of(&TYPED_NODES, &[FactKind::Type, FactKind::Shape, FactKind::Members])
        } else {
            FactNeed::none()
        }
    }

    fn matches_viewed(&self, root: &SyntaxNode, unit: &SourceUnit, views: &UnitViews) -> Vec<RuleMatch> {
        self.undefaulted(root, unit, views, &UnitTypeFacts::default())
    }

    fn matches_typed_viewed(&self, root: &SyntaxNode, unit: &SourceUnit, types: &UnitTypeFacts, views: &UnitViews) -> Vec<RuleMatch> {
        self.undefaulted(root, unit, views, types)
    }
}

/// What the check reads of one unit.
struct Context<'u> {
    root: &'u SyntaxNode,
    view: Option<&'u ScopeView>,
    types: &'u UnitTypeFacts,
    javascript: bool,
    written: OnceCell<Written<'u>>,
    narrowing: Narrowing,
}

impl<'u> Context<'u> {
    fn written(&self) -> &Written<'u> {
        self.written.get_or_init(|| Written::new(self.root, self.view))
    }
}

impl SwitchDefaultCheck {
    fn undefaulted(&self, root: &SyntaxNode, unit: &SourceUnit, views: &UnitViews, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        let javascript = unit.language() == AnalysisLanguage::JavaScript;
        let context = Context { root, view: views.scopes.as_ref(), types, javascript, written: OnceCell::new(), narrowing: Narrowing::default() };
        let mut found = Vec::new();
        for visit in visits(root, &|kind| kind == "switchStatement") {
            let Some(block) = child(visit.node, "caseBlock") else { continue };
            if child(block, "defaultClause").is_none() && misses_a_value(&context, visit.node, block, &visit.ancestors) {
                found.push(RuleMatch::at(block.span, self.message.clone()));
            }
        }
        sort_by_start(&mut found);
        found
    }
}

/// The subject of a `switch`.
fn subject_of(switch: &SyntaxNode) -> Option<&SyntaxNode> {
    child(switch, "expressionSequence").and_then(value_of)
}

/// The value of a comma expression is its last part.
fn value_of(sequence: &SyntaxNode) -> Option<&SyntaxNode> {
    sequence.children.iter().rev().find(|part| part.kind == EXPRESSION)
}

/// The expression each `case` compares with.
fn case_labels(block: &SyntaxNode) -> impl Iterator<Item = &SyntaxNode> {
    block
        .children
        .iter()
        .filter(|part| part.kind == "caseClauses")
        .flat_map(|clauses| clauses.children.iter().filter(|part| part.kind == "caseClause"))
        .filter_map(|clause| child(clause, "expressionSequence").and_then(value_of))
}

/// Whether the cases of the switch, which has no `default`, leave a value of its subject out.
fn misses_a_value(context: &Context, switch: &SyntaxNode, block: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
    let Some(subject) = subject_of(switch) else { return false };
    let labels: Vec<Option<String>> = case_labels(block).map(labels::key).collect();
    // `switch (true)` compares conditions, which no set of values covers
    if matches!(joined(unwrap(subject)).as_str(), "true" | "false") {
        return true;
    }
    if let Some(operand) = typeof_operand(subject) {
        return leaves_out(&domain::typeof_results(context, operand, ancestors), &labels);
    }
    let types = Types { context, ancestors, labels: &labels };
    match types.of(subject) {
        (Domain::Open, _) => true,
        (Domain::Unknown, _) => context.javascript,
        (Domain::Finite(values), written) => {
            leaves_out(&values, &labels) && !(!context.javascript && may_be_narrowed(context, switch, subject, ancestors, written))
        }
    }
}

/// Whether a value of `values` has no case. A label the check cannot read may be that case, and so
/// may a member of a name that is no value of the subject.
fn leaves_out(values: &std::collections::BTreeSet<String>, labels: &[Option<String>]) -> bool {
    let read = labels.iter().all(|label| label.as_ref().is_some_and(|label| !label.starts_with("m:") || values.contains(label)));
    read && values.iter().any(|value| !labels.iter().flatten().any(|label| label == value))
}

/// The `x` of `typeof x`.
fn typeof_operand(subject: &SyntaxNode) -> Option<&SyntaxNode> {
    match unwrap(subject).children.as_slice() {
        [word, operand] if leaf_text(word) == "typeof" => Some(operand),
        _ => None,
    }
}

/// Whether statements before the switch may have ruled values out that the type read does not
/// show. The type facts follow narrowing of a name, not of a member, and written types follow none.
fn may_be_narrowed(context: &Context, switch: &SyntaxNode, subject: &SyntaxNode, ancestors: &[&SyntaxNode], written: bool) -> bool {
    let name = unwrap(subject);
    let member = leaves(name).len() > 1;
    if !written && !member {
        return false;
    }
    let body = narrowing_body(context, name, ancestors);
    body.is_some_and(|body| context.narrowing.named_before(&Asked { root: context.root, view: context.view, body, switch, ancestors }, name))
}

/// The node whose earlier statements may narrow `subject`: the function around the switch that
/// declares its first name, so that an arrow function reads its own statements and an inner
/// function reads those of the function whose name it compares. A name that no function around
/// declares, such as `this` or one of the module, reads the nearest of [`BODIES`], else the file.
fn narrowing_body<'a>(context: &Context, subject: &SyntaxNode, ancestors: &[&'a SyntaxNode]) -> Option<&'a SyntaxNode> {
    let declaring = declaring_function(context, subject)
        .and_then(|function| ancestors.iter().rev().find(|node| node.span.start_offset() <= function.start_offset() && function.end_offset() <= node.span.end_offset()));
    declaring.or_else(|| ancestors.iter().rev().find(|node| BODIES.contains(&node.kind.as_str()))).or_else(|| ancestors.first()).copied()
}

/// Where the function that declares the first name of `subject` is, none for a name of the module
/// and for one the file does not declare.
fn declaring_function(context: &Context, subject: &SyntaxNode) -> Option<Span> {
    let binding = context.written().binding(subject)?;
    let scopes = context.view?.scopes().scopes();
    let mut scope = scopes.get(binding.scope)?;
    while !matches!(scope.kind, ScopeKind::Function | ScopeKind::Lambda) {
        scope = scopes.get(scope.parent?)?;
    }
    Some(scope.span)
}
