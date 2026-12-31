//! `swift-empty-collection-literal`: `x == []`, which `x.isEmpty` says. A type that can be written
//! as a literal need not have `isEmpty`, so the rule is silent where the file declares `x` as such a
//! type of its own that has none.
use super::nil_coalescing::{left_operand, named};
use super::nil_declarations::{Declarations, Read};
use super::trees::{child, compact, descendants, leaves, token};
use std::collections::{HashMap, HashSet};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

/// What a literal type may conform to and still have no `isEmpty`. Any other protocol or class
/// may give it one.
const WITHOUT_IS_EMPTY: [&str; 8] = ["Equatable", "Hashable", "Comparable", "Codable", "Encodable", "Decodable", "Sendable", "Error"];
const LITERALS: [&str; 2] = ["ExpressibleByArrayLiteral", "ExpressibleByDictionaryLiteral"];

/// The check of the rule.
pub struct EmptyCollectionLiteral {
    /// The rule's message.
    pub message: String,
}

impl RuleCheck for EmptyCollectionLiteral {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let comparisons = descendants(root, "binary_expression").into_iter().filter(|node| compares_with_empty(node));
        let comparisons: Vec<&SyntaxNode> = comparisons.collect();
        if comparisons.is_empty() {
            return Vec::new();
        }
        let literal_types = compared_literal_types(root);
        comparisons
            .into_iter()
            .filter(|comparison| !literal_types.contains(&std::ptr::from_ref(*comparison)))
            .map(|comparison| RuleMatch::at(comparison.span, self.message.clone()))
            .collect()
    }
}

/// `== []`, `!= []`, `== [:]` or `!= [:]`.
fn compares_with_empty(operation: &SyntaxNode) -> bool {
    let operator = child(operation, "binary_operator").map(compact);
    let operand = child(operation, "prefix_expression").map(compact);
    matches!(operator.as_deref(), Some("==" | "!=")) && matches!(operand.as_deref(), Some("[]" | "[:]"))
}

/// The comparisons whose left operand is declared as a literal type of the file.
fn compared_literal_types(root: &SyntaxNode) -> HashSet<*const SyntaxNode> {
    let declarations = Declarations::of(root);
    let mut literal_types: Option<HashSet<String>> = None;
    let mut found = HashSet::new();
    for &(expression, scope) in declarations.expressions() {
        let Some(operations) = child(expression, "binary_expressions") else { continue };
        for (index, comparison) in operations.children.iter().enumerate().filter(|(_, node)| compares_with_empty(node)) {
            let operand = left_operand(expression, &operations.children, index);
            let name = operand.and_then(|operand| operand.children.first().filter(|_| operand.children.len() == 1)).and_then(named);
            let Some(name) = name else { continue };
            let types = declarations.written_types(name, Read { scope, offset: comparison.span.start_offset() });
            let literal = literal_types.get_or_insert_with(|| literal_types_of(root));
            if !types.is_empty() && types.into_iter().all(|type_| type_.is_some_and(|type_| literal.contains(&compact(type_)))) {
                found.insert(std::ptr::from_ref(comparison));
            }
        }
    }
    found
}

/// What one type of the file says about itself, its extensions included.
#[derive(Default)]
struct Declared {
    literal: bool,
    may_have_is_empty: bool,
}

/// The types the file declares that a literal can write and that have no `isEmpty`.
fn literal_types_of(root: &SyntaxNode) -> HashSet<String> {
    let kinds = ["class_declaration", "struct_declaration", "extension_declaration", "union_style_enum", "raw_value_style_enum"];
    let mut types: HashMap<String, Declared> = HashMap::new();
    for declaration in kinds.iter().flat_map(|kind| descendants(root, kind)) {
        let name = ["class_name", "struct_name", "enum_name", "type_identifier"].iter().find_map(|kind| child(declaration, kind));
        let Some(name) = name.map(compact) else { continue };
        let declared = types.entry(name).or_default();
        let clause = child(declaration, "type_inheritance_clause");
        for protocol in clause.iter().flat_map(|clause| descendants(clause, "type_inheritance_item")).map(compact) {
            declared.literal |= LITERALS.contains(&protocol.as_str());
            declared.may_have_is_empty |= !LITERALS.contains(&protocol.as_str()) && !WITHOUT_IS_EMPTY.contains(&protocol.as_str());
        }
        declared.may_have_is_empty |= leaves(declaration).into_iter().any(|leaf| token(leaf) == Some("isEmpty"));
    }
    types.into_iter().filter(|(_, declared)| declared.literal && !declared.may_have_is_empty).map(|(name, _)| name).collect()
}
