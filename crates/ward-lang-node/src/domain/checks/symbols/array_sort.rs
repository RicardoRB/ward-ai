//! Reports `sort()` and `toSorted()` without a compare function on an array whose elements are
//! known not to be strings: the default order compares them as strings. Strings sort as intended,
//! and a receiver that is no array (a typed array, which sorts by number, or a class with its own
//! `sort()`) or whose element type is unknown is not reported. The receiver type is the one the
//! type facts give, or else the one the file writes.

use crate::domain::checks::TYPED_NODES;
use crate::domain::checks::scoped::support::sort_by_start;
use crate::domain::checks::type_text::{is_function_type, split_outer};
use crate::domain::checks::written::Written;
use crate::domain::checks::written::syntax::{child, joined, unwrap};
use crate::domain::checks::written::types::{element_of, members, text_of, ungrouped};
use std::cell::OnceCell;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{RuleCheck, ScopeView, UnitViews, visits};
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};

const EXPRESSION: &str = "singleExpression";
/// The element types that are never strings, besides literals, objects, functions and arrays.
const NON_STRINGS: [&str; 8] = ["number", "bigint", "boolean", "true", "false", "null", "object", "Date"];

/// The check with the message of each finding.
#[derive(Debug, Clone)]
pub struct ArraySortCompareCheck(pub String);

impl RuleCheck for ArraySortCompareCheck {
    /// Finds nothing: the check reads the scopes of the unit.
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn needs(&self) -> FactNeed {
        FactNeed::of(&TYPED_NODES, &[FactKind::Type])
    }

    fn matches_viewed(&self, root: &SyntaxNode, _unit: &SourceUnit, views: &UnitViews) -> Vec<RuleMatch> {
        self.unsorted(root, views, &UnitTypeFacts::default())
    }

    fn matches_typed_viewed(
        &self,
        root: &SyntaxNode,
        _unit: &SourceUnit,
        types: &UnitTypeFacts,
        views: &UnitViews,
    ) -> Vec<RuleMatch> {
        self.unsorted(root, views, types)
    }
}

/// What the check reads a unit with. What the file writes is read only when a sort needs it.
struct Reader<'u> {
    root: &'u SyntaxNode,
    view: Option<&'u ScopeView>,
    types: &'u UnitTypeFacts,
    written: OnceCell<Written<'u>>,
}

impl ArraySortCompareCheck {
    fn unsorted(&self, root: &SyntaxNode, views: &UnitViews, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        let reader = Reader { root, view: views.scopes.as_ref(), types, written: OnceCell::new() };
        let mut found: Vec<RuleMatch> = visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .filter(|visit| {
                sorted_receiver(visit.node).is_some_and(|receiver| reader.sorts_non_strings(receiver, &visit.ancestors))
            })
            .map(|visit| RuleMatch::at(visit.node.span, self.0.clone()))
            .collect();
        sort_by_start(&mut found);
        found
    }
}

impl<'u> Reader<'u> {
    fn written(&self) -> &Written<'u> {
        self.written.get_or_init(|| Written::new(self.root, self.view))
    }

    /// Whether the receiver is an array known to hold something other than strings.
    fn sorts_non_strings(&self, receiver: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
        if self.literal_holds_non_string(receiver, ancestors) {
            return true;
        }
        self.type_text(receiver, ancestors).is_some_and(|ty| self.holds_non_strings(&ty))
    }

    /// The type of a value: the fact, unless it says nothing, or else what the file writes.
    fn type_text(&self, value: &SyntaxNode, ancestors: &[&SyntaxNode]) -> Option<String> {
        match self.types.type_of(&value.span).filter(|ty| !matches!(ty.name.as_str(), "any" | "unknown")) {
            Some(ty) => Some(text_of(ty)),
            None => self.written().type_of(value, ancestors),
        }
    }

    /// `[10, x]`: one element that is no string is enough, whatever the others are.
    fn literal_holds_non_string(&self, receiver: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
        let value = unwrap(receiver);
        let Some(list) = (value.kind == "arrayLiteral").then(|| child(value, "elementList")).flatten() else {
            return false;
        };
        list.children
            .iter()
            .filter(|element| element.kind == "arrayElement" && child(element, "'...'").is_none())
            .filter_map(|element| child(element, EXPRESSION))
            .any(|element| {
                matches!(unwrap(element).kind.as_str(), "objectLiteral" | "anonymousFunction")
                    || self.type_text(element, ancestors).is_some_and(|ty| self.any_member_is_no_string(&ty))
            })
    }

    /// Whether every member of the type, `null` and `undefined` aside, is an array or a tuple with
    /// an element that is no string.
    fn holds_non_strings(&self, ty: &str) -> bool {
        let mut arrays = members(ty).into_iter().filter(|member| !matches!(*member, "null" | "undefined")).peekable();
        arrays.peek().is_some()
            && arrays.all(|array| elements(array).iter().any(|element| self.any_member_is_no_string(element)))
    }

    fn any_member_is_no_string(&self, element: &str) -> bool {
        members(ungrouped(element)).into_iter().any(|member| self.is_no_string(member))
    }

    /// Whether a type is known to hold no string. A named type that the file does not declare as a
    /// class or interface may be a string enum or a type parameter, so it is not one.
    fn is_no_string(&self, member: &str) -> bool {
        let number = member.strip_prefix('-').unwrap_or(member).starts_with(|c: char| c.is_ascii_digit());
        let structural = member.starts_with(['{', '[']) || member.starts_with("readonly ") || is_function_type(member);
        number
            || structural
            || NON_STRINGS.contains(&member)
            || !elements(member).is_empty()
            || self.written().is_declared_type(member.split('<').next().unwrap_or(member))
    }
}

/// The element types of an array or tuple type, none for any other type.
fn elements(ty: &str) -> Vec<String> {
    if let Some(element) = element_of(ty) {
        return vec![element];
    }
    let tuple = ty.strip_prefix("readonly ").unwrap_or(ty);
    let Some(inner) = tuple.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')) else { return Vec::new() };
    split_outer(inner, ',').into_iter().filter(|part| !part.is_empty()).map(tuple_element).collect()
}

/// The type of one place of a tuple, without its label, `?` or `...`.
fn tuple_element(part: &str) -> String {
    let typed = split_outer(part, ':').pop().unwrap_or(part).trim_end_matches('?');
    match typed.strip_prefix("...") {
        Some(rest) => element_of(rest).unwrap_or_default(),
        None => typed.to_owned(),
    }
}

/// The receiver of `receiver.sort()` or `receiver.toSorted()`, also behind `?.` or `!.`.
fn sorted_receiver(call: &SyntaxNode) -> Option<&SyntaxNode> {
    let [callee, arguments] = call.children.as_slice() else { return None };
    let (receiver, dot, member) = match callee.children.as_slice() {
        [receiver, dot, member] => (receiver, dot, member),
        [receiver, bang, dot, member] if bang.kind == "'!'" => (receiver, dot, member),
        _ => return None,
    };
    let without_compare = arguments.kind == "arguments" && joined(arguments) == "()";
    let sorts = matches!(joined(dot).as_str(), "." | "?.") && matches!(joined(member).as_str(), "sort" | "toSorted");
    (without_compare && sorts).then_some(receiver)
}
