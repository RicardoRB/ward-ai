//! Reports a fragment that wraps nothing it needs to, as Biome 2.5.15's `noUselessFragments`
//! does. A `<Fragment>` element counts when its name resolves to React's fragment.
use super::jsx;
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::scope::{Binding, BindingKind, NameReference, UnitScopes};
use ward_analysis_engine::domain::check::{RuleCheck, UnitViews, Visit, text, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

/// How many ancestors up from the wrapper of an expression the value of a JSX attribute sits.
const ATTRIBUTE_VALUE_DEPTH: usize = 3;

const NAME: &str = "jsxElementName";
const FRAGMENT_NAME: &str = "Fragment";
const REACT_GLOBAL: &str = "React";
const REACT_MODULES: [&str; 5] = [
    "react",
    "preact/compat",
    "preact/hooks",
    "@rbxts/react",
    "@rbxts-js/react",
];
const EXPRESSION: &str = "singleExpression";
const PRESERVING: [&str; 3] = [
    "variableDeclaration",
    "arrowFunctionBody",
    "propertyAssignment",
];
const LOGICAL_OPERATORS: [&str; 3] = ["&&", "||", "??"];

/// Where a fragment stands, which decides whether it may go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Context {
    Preserved,
    Returned,
    Attribute,
    Logical,
    ExpressionChild,
    List,
    Other,
}

/// Reports a useless fragment, at the fragment.
#[derive(Debug, Clone)]
pub struct UselessFragmentsCheck(pub String);

impl RuleCheck for UselessFragmentsCheck {
    /// Finds nothing: the check reads the scopes of the unit.
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn matches_viewed(
        &self,
        root: &SyntaxNode,
        unit: &SourceUnit,
        views: &UnitViews,
    ) -> Vec<RuleMatch> {
        let Some(view) = views.scopes.as_ref() else {
            return Vec::new();
        };
        let by_start = references_by_start(view.scopes());
        visits(root, &|kind| kind == jsx::FRAGMENT || kind == jsx::ELEMENT)
            .into_iter()
            .filter(|visit| {
                visit.node.kind == jsx::FRAGMENT || is_fragment_element(visit.node, &by_start)
            })
            .filter(|visit| reported(visit.node, &chain_of(visit), unit.text()))
            .map(|visit| RuleMatch::at(visit.node.span, self.0.clone()))
            .collect()
    }
}

pub(super) fn references_by_start(scopes: &UnitScopes) -> BTreeMap<usize, &NameReference> {
    scopes
        .references()
        .iter()
        .map(|reference| (reference.span.start_offset(), reference))
        .collect()
}

fn is_fragment_element(element: &SyntaxNode, by_start: &BTreeMap<usize, &NameReference>) -> bool {
    let Some(opening) = jsx::child(element, jsx::OPENING) else {
        return false;
    };
    jsx::child(opening, NAME).is_some_and(|name| names_react_fragment(name, by_start))
        && !jsx::has_attribute(opening, "key")
}

fn names_react_fragment(name: &SyntaxNode, by_start: &BTreeMap<usize, &NameReference>) -> bool {
    let binding = by_start
        .get(&name.span.start_offset())
        .and_then(|reference| reference.resolved.as_ref());
    let written = text(name);
    match written.split_once('.') {
        None => binding.map_or(written == FRAGMENT_NAME, named_react_fragment),
        Some((object, member)) => {
            member == FRAGMENT_NAME && binding.map_or(object == REACT_GLOBAL, react_module)
        }
    }
}

fn named_react_fragment(binding: &Binding) -> bool {
    react_module(binding)
        && binding
            .origin
            .as_ref()
            .is_some_and(|origin| origin.member == FRAGMENT_NAME)
}

pub(super) fn react_module(binding: &Binding) -> bool {
    binding.kind == BindingKind::Import
        && binding
            .origin
            .as_ref()
            .is_some_and(|origin| REACT_MODULES.contains(&origin.specifier.as_str()))
}

/// The ancestors of a fragment, and the element itself for a `<Fragment>` element, whose
/// children are one level further down.
fn chain_of<'t>(visit: &Visit<'t>) -> Vec<&'t SyntaxNode> {
    if visit.node.kind == jsx::FRAGMENT {
        visit.ancestors.clone()
    } else {
        visit.chain()
    }
}

fn context(ancestors: &[&SyntaxNode]) -> Context {
    let Some(wrapper) = ancestors
        .len()
        .checked_sub(1)
        .filter(|wrapper| *wrapper >= 1)
    else {
        return Context::Other;
    };
    let parent = ancestors[wrapper - 1];
    if parent.kind == jsx::ELEMENT || parent.kind == jsx::FRAGMENT {
        return Context::List;
    }
    if parent.kind != EXPRESSION || wrapper < 2 {
        return Context::Other;
    }
    expression_context(ancestors, wrapper)
}

fn expression_context(ancestors: &[&SyntaxNode], wrapper: usize) -> Context {
    let outer = ancestors[wrapper - 2];
    if outer.kind == jsx::EXPRESSION_CHILD {
        let in_attribute = wrapper >= ATTRIBUTE_VALUE_DEPTH && ancestors[wrapper - ATTRIBUTE_VALUE_DEPTH].kind == "jsxAttributeValue";
        return if in_attribute {
            Context::Attribute
        } else {
            Context::ExpressionChild
        };
    }
    if outer.kind == EXPRESSION && is_logical(outer) {
        return Context::Logical;
    }
    if outer.kind == "returnStatement" {
        return Context::Returned;
    }
    if PRESERVING.contains(&outer.kind.as_str()) {
        Context::Preserved
    } else {
        Context::Other
    }
}

fn is_logical(expression: &SyntaxNode) -> bool {
    expression
        .children
        .iter()
        .any(|child| LOGICAL_OPERATORS.contains(&text(child).as_str()))
}

fn reported(fragment: &SyntaxNode, ancestors: &[&SyntaxNode], source: &str) -> bool {
    let context = context(ancestors);
    if context == Context::Preserved
        || fragment
            .children
            .iter()
            .any(|child| keeps_fragment(child, context))
    {
        return false;
    }
    let significant: Vec<&SyntaxNode> = fragment
        .children
        .iter()
        .filter(|child| counts(child, source))
        .collect();
    match significant.as_slice() {
        [] => true,
        [only] => single_child_reported(only, context, ancestors),
        _ => context == Context::List,
    }
}

fn keeps_fragment(child: &SyntaxNode, context: Context) -> bool {
    let in_expression = matches!(context, Context::ExpressionChild | Context::Logical);
    child.kind == jsx::TEXT && in_expression
        || child.kind == jsx::EXPRESSION_CHILD && context == Context::Logical
}

fn counts(child: &SyntaxNode, source: &str) -> bool {
    if child.kind == jsx::TEXT {
        let raw = jsx::raw(child, source);
        return !(jsx::is_blank(raw) && raw.contains('\n'));
    }
    child.kind == jsx::ELEMENT || child.kind == jsx::EXPRESSION_CHILD
}

fn single_child_reported(child: &SyntaxNode, context: Context, ancestors: &[&SyntaxNode]) -> bool {
    if child.kind == jsx::TEXT {
        return text_child_reported(context, ancestors);
    }
    // `<>{value}</>` outside a list of children turns a bare value into an element: it is needed
    !(child.kind == jsx::EXPRESSION_CHILD
        && matches!(context, Context::Returned | Context::Logical | Context::Other))
}

fn text_child_reported(context: Context, ancestors: &[&SyntaxNode]) -> bool {
    if matches!(context, Context::Attribute | Context::Returned) {
        return false;
    }
    ancestors
        .len()
        .checked_sub(2)
        .is_some_and(|container| ancestors[container].kind == jsx::FRAGMENT)
}
