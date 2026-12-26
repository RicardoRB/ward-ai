//! The check of names a scope declares more than once, and the declaration kinds it reads.

use super::support::{ViewedCheck, fill};
use std::collections::{BTreeSet, HashMap};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::scope::{BUILTIN_ID, Binding, MODULE_ID};
use ward_analysis_engine::domain::check::{ScopeView, text};
use ward_analysis_engine::domain::rule::RuleMatch;

const CLASS: &str = "classDeclaration";
const INTERFACE: &str = "interfaceDeclaration";
const NAMESPACE: &str = "namespaceDeclaration";
const FUNCTION: &str = "functionDeclaration";
const EXPRESSION: &str = "anonymousFunction";
/// The kind of the name of a named function expression, which lives in a scope of its own.
const EXPRESSION_NAME: &str = "functionExpressionName";
const ENUM: &str = "enumDeclaration";
const TYPE_ALIAS: &str = "typeAliasDeclaration";
const NAMED: [&str; 6] = [
    INTERFACE,
    TYPE_ALIAS,
    ENUM,
    CLASS,
    NAMESPACE,
    FUNCTION,
];

/// The kind of each named TypeScript declaration of a tree, keyed by the offset of its name. The
/// kind is the grammar rule of the declaration, such as `interfaceDeclaration`; the name of a
/// function expression has the kind `functionExpressionName`.
#[must_use]
pub fn declaration_kinds(root: &SyntaxNode) -> HashMap<usize, String> {
    let mut found = HashMap::new();
    collect_kinds(root, false, &mut found);
    found
}

fn collect_kinds(node: &SyntaxNode, in_expression: bool, found: &mut HashMap<usize, String>) {
    if NAMED.contains(&node.kind.as_str()) {
        let name = node
            .children
            .iter()
            .find(|child| child.kind == "identifier" || child.kind == "namespaceName");
        if let Some(leaf) = name.and_then(super::support::first_identifier_leaf) {
            let kind = if in_expression && node.kind == FUNCTION { EXPRESSION_NAME } else { node.kind.as_str() };
            found.insert(leaf.span.start_offset(), kind.to_owned());
        }
    }
    let expression = node.kind == EXPRESSION;
    for child in &node.children {
        collect_kinds(child, expression, found);
    }
}

/// Whether the tree holds an import or export declaration, or a `require(...)` call, which makes
/// the file a CommonJS module: its top level is the function scope of the module, not the global one.
fn is_module(node: &SyntaxNode) -> bool {
    matches!(node.kind.as_str(), "importStatement" | "exportStatement")
        || is_top_level_export(node)
        || is_require_call(node)
        || node.children.iter().any(is_module)
}

/// A TypeScript `export function ...` or `export const ...`, which has its `export` token under the
/// source element rather than an `exportStatement`.
fn is_top_level_export(node: &SyntaxNode) -> bool {
    node.kind == "sourceElement" && node.children.first().is_some_and(|first| first.kind == "'export'")
}

fn is_require_call(node: &SyntaxNode) -> bool {
    node.kind == "singleExpression"
        && matches!(node.children.as_slice(), [callee, arguments] if arguments.kind == "arguments" && text(callee) == "require")
}

/// The options of [`RedeclareCheck`].
#[derive(Debug, Clone)]
pub struct RedeclareOptions {
    /// Whether a global declaration of a built-in name is reported.
    pub builtin_globals: bool,
    /// Whether TypeScript declarations that merge are not reported.
    pub ignore_declaration_merge: bool,
    /// The environments whose built-in names are defined, such as `browser`.
    pub environments: BTreeSet<String>,
}

/// Reports a name that a scope declares more than once, like ESLint `no-redeclare`: each
/// declaration after the first is reported at its name. With `ignore_declaration_merge`,
/// TypeScript declarations that merge are not reported, as typescript-eslint does.
#[derive(Debug, Clone)]
pub struct RedeclareCheck {
    options: RedeclareOptions,
    message: String,
    builtin_message: String,
}

impl RedeclareCheck {
    /// The check; `{value}` in both messages is the name.
    #[must_use]
    pub const fn new(options: RedeclareOptions, message: String, builtin_message: String) -> Self {
        Self {
            options,
            message,
            builtin_message,
        }
    }

    fn builtin_redeclarations<'b>(
        &self,
        bindings: &'b [Binding],
        builtins: &BTreeSet<&str>,
        kinds: &HashMap<usize, String>,
        matches: &mut Vec<RuleMatch>,
    ) {
        let (global, others): (Vec<&'b Binding>, Vec<&'b Binding>) = bindings
            .iter()
            .partition(|binding| {
                builtins.contains(binding.name.as_str()) && !declares_only_a_type(binding, kinds)
            });
        for binding in global {
            matches.push(RuleMatch::at(
                binding.declaration,
                fill(&self.builtin_message, &binding.name),
            ));
        }
        self.redeclarations(&others, kinds, matches);
    }

    /// The bindings of a scope grouped by name; each reported binding is a redeclaration.
    fn redeclarations(
        &self,
        bindings: &[&Binding],
        kinds: &HashMap<usize, String>,
        matches: &mut Vec<RuleMatch>,
    ) {
        let mut order: Vec<&str> = Vec::new();
        let mut by_name: HashMap<&str, Vec<&Binding>> = HashMap::new();
        for binding in bindings {
            let group = by_name.entry(binding.name.as_str()).or_default();
            if group.is_empty() {
                order.push(binding.name.as_str());
            }
            group.push(binding);
        }
        for name in order {
            for binding in self.reported_of(&by_name[name], kinds) {
                matches.push(RuleMatch::at(
                    binding.declaration,
                    fill(&self.message, &binding.name),
                ));
            }
        }
    }

    /// The declarations of one name that are reported: every one after the first that shares a
    /// declaration space with an earlier one, unless the declarations merge, when the merge rules
    /// of typescript-eslint decide.
    fn reported_of<'b>(
        &self,
        group: &[&'b Binding],
        kinds: &HashMap<usize, String>,
    ) -> Vec<&'b Binding> {
        let found: Vec<&str> = group
            .iter()
            .map(|binding| {
                kinds
                    .get(&binding.declaration.start_offset())
                    .map_or("", String::as_str)
            })
            .collect();
        let candidates = if self.options.ignore_declaration_merge && group.len() > 1 {
            self.merge_candidates(group, &found)
        } else {
            group.iter().skip(1).copied().collect()
        };
        candidates
            .into_iter()
            .filter(|binding| {
                let at = group.iter().position(|other| std::ptr::eq(*other, *binding));
                at.is_some_and(|at| (0..at).any(|before| shares_space(found[before], found[at])))
            })
            .collect()
    }

    fn merge_candidates<'b>(&self, group: &[&'b Binding], found: &[&str]) -> Vec<&'b Binding> {
        let merges = [
            ([CLASS, INTERFACE, NAMESPACE], CLASS),
            ([FUNCTION, NAMESPACE, NAMESPACE], FUNCTION),
            ([ENUM, NAMESPACE, NAMESPACE], ENUM),
        ];
        merges
            .iter()
            .find(|(allowed, _)| found.iter().all(|kind| allowed.contains(kind)))
            .map_or_else(
                || group.iter().skip(1).copied().collect(),
                |(_, kind)| only_when_repeated(group, found, kind),
            )
    }
}

/// Whether the binding is an interface or a type alias: a global script may declare one to merge
/// with or augment a global type (`interface ImportMeta`), which redeclares no built-in variable.
fn declares_only_a_type(binding: &Binding, kinds: &HashMap<usize, String>) -> bool {
    kinds
        .get(&binding.declaration.start_offset())
        .is_some_and(|kind| kind == INTERFACE || kind == TYPE_ALIAS)
}

/// Whether two declarations of one name live in the same declaration space: a type alias or an
/// interface only declares a type, a class or an enum both a type and a value, anything else
/// (a variable, a function, a parameter) a value. The name of a function expression is bound in a
/// scope between the function and its surroundings, so it shares a space with no other.
fn shares_space(first: &str, second: &str) -> bool {
    if first == EXPRESSION_NAME || second == EXPRESSION_NAME {
        return false;
    }
    let spaces = |kind: &str| {
        let types = kind == INTERFACE || kind == TYPE_ALIAS || kind == CLASS || kind == ENUM;
        let values = kind != INTERFACE && kind != TYPE_ALIAS;
        (types, values)
    };
    let (first, second) = (spaces(first), spaces(second));
    (first.0 && second.0) || (first.1 && second.1)
}

/// The declarations of `kind` when there are several; a single one merges safely.
fn only_when_repeated<'b>(group: &[&'b Binding], found: &[&str], kind: &str) -> Vec<&'b Binding> {
    let same: Vec<&Binding> = group
        .iter()
        .zip(found)
        .filter(|(_, found)| **found == kind)
        .map(|(binding, _)| *binding)
        .collect();
    if same.len() > 1 { same } else { Vec::new() }
}

impl ViewedCheck for RedeclareCheck {
    fn scoped(&self, root: &SyntaxNode, _unit: &SourceUnit, view: &ScopeView) -> Vec<RuleMatch> {
        let scopes = view.scopes_in(&self.options.environments);
        let builtins: BTreeSet<&str> = scopes.scopes()[BUILTIN_ID]
            .bindings
            .iter()
            .map(|binding| binding.name.as_str())
            .collect();
        let script = !is_module(root);
        let kinds = declaration_kinds(root);
        let mut matches = Vec::new();
        for scope in scopes.scopes() {
            if self.options.builtin_globals
                && script
                && !self.options.environments.is_empty()
                && scope.id == MODULE_ID
            {
                self.builtin_redeclarations(&scope.bindings, &builtins, &kinds, &mut matches);
            } else {
                let all: Vec<&Binding> = scope.bindings.iter().collect();
                self.redeclarations(&all, &kinds, &mut matches);
            }
        }
        matches
    }
}
