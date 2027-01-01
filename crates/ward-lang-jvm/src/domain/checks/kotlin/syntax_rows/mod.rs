//! The Kotlin checks of the catalog rows that read the syntax tree: names, modifiers, imports,
//! boolean expressions, nesting and the members of a class. Each finder reports the places of one
//! rule; `SyntaxRowCheck` pairs a finder with the options of its rule body.
mod annotations;
mod arrays;
mod callee;
mod known;
mod receivers;
mod resolution;
mod scopes;
mod shadowing;
mod chains;
mod classes;
mod collections;
mod elsewhere;
mod coupling;
mod expressions;
mod finally_returns;
mod forbidden;
mod imports;
mod instances;
mod lambdas;
mod layout;
mod members;
mod names;
mod nullable;
mod properties;
mod public_modifier;
mod suspensions;
mod tables;
mod variables;
mod visibility;

pub use annotations::{annotation_location, annotation_on_same_line};
pub use arrays::array_trailing_comma;
pub use chains::{cascading_call_wrapping, max_chained_calls_on_same_line, replace_safe_call_chain_with_run};
pub use collections::{could_be_sequence, dont_downcast_collection_types, explicit_element_access, named_arguments};
pub use coupling::{class_data_abstraction_coupling, class_fan_out_complexity, coupling_between_objects, n_path_complexity};
pub use finally_returns::return_from_finally;
pub use forbidden::{forbidden_annotation, forbidden_method_call};
pub use suspensions::suspend_fun_swallowed_cancellation;
pub use properties::{property_used_before_declaration, unnecessary_inner_class};
pub use public_modifier::redundant_public;
pub use classes::{class_ordering, complex_interface, method_overloading, use_data_class};
pub use imports::{custom_import_order, import_order, unnecessary_fully_qualified_type};
pub use lambdas::{braces_on_when_statements, multiline_lambda_it_parameter, unnecessary_braces_around_trailing_lambda};
pub use expressions::{
    collapsible_if, nested_for_depth, nested_if_depth, nested_try_depth, simplify_boolean_expression,
    simplify_boolean_return, string_literal_equality,
};
pub use layout::{need_braces, trailing_comment};
pub use members::{
    covariant_equals, equals_hash_code, mutable_exception, no_clone, protected_member_in_final_class,
};
pub use names::{abbreviation_as_word_in_name, modifier_order, parameter_name, redundant_import};

use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, leaf_text, leaves, text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_analysis_engine::domain::rule::RuleMatch;

/// What a rule body gives its finder.
pub struct Options {
    /// The message of each finding; `{value}` and `{max}` are filled in.
    pub message: String,
    /// The limit of a counting rule.
    pub max: usize,
    /// The pattern a name must match, for a naming rule.
    pub pattern: Option<JavaRegex>,
    /// The names a rule forbids or counts out, as its body lists them.
    pub names: BTreeSet<String>,
}

impl Options {
    /// The message with its placeholders replaced.
    pub(crate) fn say(&self, value: &str) -> String {
        self.message
            .replace("{value}", value)
            .replace("{max}", &self.max.to_string())
    }
}

/// Finds the places of one rule in a tree.
pub type Find = fn(&SyntaxNode, &Options) -> Vec<RuleMatch>;

/// A check made of a finder and the options of the rule body.
pub struct SyntaxRowCheck {
    options: Options,
    find: Find,
}

impl SyntaxRowCheck {
    /// A check that reports where `find` says.
    #[must_use]
    pub const fn new(options: Options, find: Find) -> Self {
        Self { options, find }
    }
}

impl RuleCheck for SyntaxRowCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        (self.find)(root, &self.options)
    }
}

/// The kinds the grammar stacks between an expression and its operands, one level of precedence
/// each; a node of one of them with a single child only wraps that child.
const WRAPPERS: [&str; 17] = [
    "expression",
    "blockLevelExpression",
    "conditionalExpression",
    "disjunction",
    "conjunction",
    "equalityComparison",
    "comparison",
    "namedInfix",
    "elvisExpression",
    "infixFunctionCall",
    "rangeExpression",
    "additiveExpression",
    "multiplicativeExpression",
    "typeRHS",
    "prefixUnaryExpression",
    "postfixUnaryExpression",
    "atomicExpression",
];

/// Whether `node` only wraps its single child.
pub(crate) fn is_wrapper(node: &SyntaxNode) -> bool {
    node.children.len() == 1 && WRAPPERS.contains(&node.kind.as_str())
}

/// The operand below the wrappers of `node`.
pub(crate) fn operand(node: &SyntaxNode) -> &SyntaxNode {
    let mut current = node;
    while is_wrapper(current) {
        current = &current.children[0];
    }
    current
}

/// The first child of `node` of `kind`.
pub(crate) fn child<'a>(node: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    node.children.iter().find(|c| c.kind == kind)
}

/// Whether `node` has a token child spelled `word`, as `'else'` or `'var'`.
pub(crate) fn has_token(node: &SyntaxNode, word: &str) -> bool {
    node.children.iter().any(|c| leaf_text(c) == word)
}

/// Whether a modifier list of `declaration` holds the keyword `word`.
pub(crate) fn has_modifier(declaration: &SyntaxNode, word: &str) -> bool {
    declaration
        .children
        .iter()
        .filter(|c| c.kind == "modifierList" || c.kind == "functionModifierList")
        .flat_map(|list| leaves(list))
        .any(|leaf| leaf_text(leaf) == word)
}

/// The name of a function declaration.
pub(crate) fn function_name(function: &SyntaxNode) -> String {
    child(function, "identifier").map(text).unwrap_or_default()
}

/// The types of the parameters of a function declaration, without spaces.
pub(crate) fn parameter_types(function: &SyntaxNode) -> Vec<String> {
    child(function, "functionValueParameters")
        .into_iter()
        .flat_map(|list| list.children.iter())
        .filter(|c| c.kind == "functionValueParameter")
        .map(|parameter| {
            child(parameter, "parameter")
                .and_then(|p| child(p, "type"))
                .map(text)
                .unwrap_or_default()
        })
        .collect()
}

/// The function declarations that are direct members of a class body.
pub(crate) fn member_functions(body: &SyntaxNode) -> Vec<&SyntaxNode> {
    body.children
        .iter()
        .filter(|member| member.kind == "classMemberDeclaration")
        .filter_map(|member| child(member, "functionDeclaration"))
        .collect()
}

/// The imports of a file as written, `a.b.C` for each, aliased ones included.
pub(crate) fn imported(root: &SyntaxNode) -> Vec<String> {
    visits(root, &|kind| kind == "importHeader")
        .into_iter()
        .filter_map(|visit| child(visit.node, "identifier").map(text))
        .collect()
}

/// The names the file declares with one of `kinds`: functions, classes, objects or type aliases.
pub(crate) fn declared(root: &SyntaxNode, kinds: &[&str]) -> BTreeSet<String> {
    visits(root, &|kind| kinds.contains(&kind))
        .into_iter()
        .filter_map(|visit| child(visit.node, "identifier").or_else(|| child(visit.node, "simpleIdentifier")))
        .map(text)
        .collect()
}
