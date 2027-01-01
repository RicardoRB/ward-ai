//! The checks of imports and exports that only carry types without saying `type`.

use super::support::{ViewedCheck, child, children, holds_offset};
use crate::domain::scopes::DECORATOR_METADATA;
use std::collections::HashMap;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::scope::{
    BUILTIN_ID, Binding, BindingFlag, BindingKind, NameReference, ReferenceAccess, UnitScopes,
};
use ward_analysis_engine::domain::check::ScopeView;
use ward_analysis_engine::domain::rule::RuleMatch;

const TYPE_KINDS: [&str; 5] = [
    "type_",
    "typeAnnotation",
    "typeArguments",
    "typeParameters",
    "implementsClause",
];
const TYPE_MODIFIER: &str = "typeOnlyModifier";

/// Quotes the names and joins them the way typescript-eslint does: "A", "B" and "C".
fn quoted(names: &[String]) -> String {
    let quoted: Vec<String> = names.iter().map(|name| format!("\"{name}\"")).collect();
    match quoted.split_last() {
        Some((last, head)) if !head.is_empty() => format!("{} and {last}", head.join(", ")),
        Some((last, _)) => last.clone(),
        None => String::new(),
    }
}

/// Whether the leaf at `offset` sits under a type node; none when no leaf is there.
fn type_at(node: &SyntaxNode, offset: usize, in_type: bool) -> Option<bool> {
    if !holds_offset(&node.span, offset) {
        return None;
    }
    let typed = in_type || TYPE_KINDS.contains(&node.kind.as_str());
    if node.children.is_empty() {
        return Some(typed);
    }
    node.children
        .iter()
        .find_map(|child| type_at(child, offset, typed))
}

/// The span of the import statement that declares the binding at `offset`.
fn import_statement(node: &SyntaxNode, offset: usize) -> Option<Span> {
    if node.kind == "importStatement" && holds_offset(&node.span, offset) {
        return Some(node.span);
    }
    node.children
        .iter()
        .find_map(|child| import_statement(child, offset))
}

/// Whether the binding has uses and each of them is in a type position.
fn type_only(root: &SyntaxNode, binding: &Binding, scopes: &UnitScopes) -> bool {
    let uses: Vec<&NameReference> = scopes
        .uses_of(binding)
        .into_iter()
        .filter(|use_| use_.access != ReferenceAccess::Write)
        .collect();
    !uses.is_empty()
        && uses
            .iter()
            .all(|use_| type_at(root, use_.span.start_offset(), false).unwrap_or(false))
}

/// Whether the file has a decorator and the compiler emits decorator metadata for it: a type
/// written on a decorated declaration is then a value at run time.
fn reads_types_at_run_time(root: &SyntaxNode, scopes: &UnitScopes) -> bool {
    let emits = scopes.scopes().get(BUILTIN_ID).is_some_and(|scope| {
        scope.bindings.iter().any(|binding| binding.name == DECORATOR_METADATA)
    });
    emits && has_decorator(root)
}

fn has_decorator(node: &SyntaxNode) -> bool {
    node.kind == "decoratorList" || node.children.iter().any(has_decorator)
}

/// Reports an import declaration whose bindings are only used as types, without `import type`,
/// like typescript-eslint's `consistent-type-imports`.
#[derive(Debug, Clone)]
pub struct TypeOnlyImportCheck {
    message: String,
    partial_message: String,
}

impl TypeOnlyImportCheck {
    /// The check; `{names}` in the partial message lists the type-only names.
    #[must_use]
    pub const fn new(message: String, partial_message: String) -> Self {
        Self {
            message,
            partial_message,
        }
    }

    fn report(&self, statement: Span, uses: &[(String, bool)]) -> Option<RuleMatch> {
        let types: Vec<String> = uses
            .iter()
            .filter(|(_, typed)| *typed)
            .map(|(name, _)| name.clone())
            .collect();
        if types.is_empty() {
            return None;
        }
        let message = if types.len() == uses.len() {
            self.message.clone()
        } else {
            self.partial_message.replace("{names}", &quoted(&types))
        };
        Some(RuleMatch::at(statement, message))
    }
}

impl ViewedCheck for TypeOnlyImportCheck {
    fn scoped(&self, root: &SyntaxNode, _unit: &SourceUnit, view: &ScopeView) -> Vec<RuleMatch> {
        let scopes = view.scopes();
        if reads_types_at_run_time(root, scopes) {
            return Vec::new();
        }
        let mut order: Vec<Span> = Vec::new();
        let mut statements: HashMap<Span, Vec<(String, bool)>> = HashMap::new();
        let imports = scopes.bindings().into_iter().filter(|binding| {
            binding.kind == BindingKind::Import && !binding.has(BindingFlag::TypeOnly)
        });
        for binding in imports {
            if let Some(statement) = import_statement(root, binding.declaration.start_offset()) {
                let uses = statements.entry(statement).or_default();
                if uses.is_empty() {
                    order.push(statement);
                }
                uses.push((binding.name.clone(), type_only(root, binding, scopes)));
            }
        }
        order
            .into_iter()
            .filter_map(|statement| self.report(statement, &statements[&statement]))
            .collect()
    }
}

/// Reports each local export clause that exports only types, without `export type`, like
/// typescript-eslint's `consistent-type-exports`. Re-exports, `export type` clauses and specifiers
/// written `type X` are left alone.
#[derive(Debug, Clone)]
pub struct TypeOnlyExportCheck {
    message: String,
    partial_message: String,
}

const BLOCK: &str = "exportFromBlock";
const ITEMS: &str = "exportModuleItems";

/// The first token of a node that has text, in source order.
fn first_leaf(node: &SyntaxNode) -> &SyntaxNode {
    node.children
        .iter()
        .find(|child| child.span.start_offset() < child.span.end_offset())
        .map_or(node, first_leaf)
}

impl TypeOnlyExportCheck {
    /// The check; the partial message fills `{names}`, `{noun}` and `{verb}`.
    #[must_use]
    pub const fn new(message: String, partial_message: String) -> Self {
        Self {
            message,
            partial_message,
        }
    }

    /// Whether the statement is an `export {...}` clause without a module or a type keyword.
    fn local_items(statement: &SyntaxNode) -> Option<&SyntaxNode> {
        if !children(statement, TYPE_MODIFIER).is_empty() {
            return None;
        }
        let block = child(statement, BLOCK)?;
        if child(block, "importFrom").is_some() {
            return None;
        }
        child(block, ITEMS)
    }

    fn clause(
        &self,
        statement: &SyntaxNode,
        resolved: &HashMap<usize, &NameReference>,
    ) -> Option<RuleMatch> {
        let items = Self::local_items(statement)?;
        let mut types = Vec::new();
        let mut exports = 0;
        for alias in children(items, "exportAliasName") {
            if children(alias, TYPE_MODIFIER).is_empty() {
                exports += 1;
                types.extend(Self::type_name(alias, resolved));
            }
        }
        if types.is_empty() {
            return None;
        }
        let message = if types.len() == exports {
            self.message.clone()
        } else {
            self.partial(&types)
        };
        Some(RuleMatch::at(statement.span, message))
    }

    /// The local name of an alias when the name resolves to a type-only binding.
    fn type_name(alias: &SyntaxNode, resolved: &HashMap<usize, &NameReference>) -> Option<String> {
        let name = child(alias, "moduleExportName")?;
        let reference = resolved.get(&first_leaf(name).span.start_offset())?;
        reference
            .resolved
            .as_ref()
            .is_some_and(|binding| binding.has(BindingFlag::TypeOnly))
            .then(|| reference.name.clone())
    }

    fn partial(&self, types: &[String]) -> String {
        let single = types.len() == 1;
        self.partial_message
            .replace("{names}", &quoted(types))
            .replace("{noun}", if single { "export" } else { "exports" })
            .replace("{verb}", if single { "is" } else { "are" })
    }

    fn collect(
        &self,
        node: &SyntaxNode,
        resolved: &HashMap<usize, &NameReference>,
        out: &mut Vec<RuleMatch>,
    ) {
        if node.kind == "exportStatement" {
            out.extend(self.clause(node, resolved));
        }
        for child in &node.children {
            self.collect(child, resolved, out);
        }
    }
}

impl ViewedCheck for TypeOnlyExportCheck {
    fn scoped(&self, root: &SyntaxNode, _unit: &SourceUnit, view: &ScopeView) -> Vec<RuleMatch> {
        let resolved: HashMap<usize, &NameReference> = view
            .scopes()
            .references()
            .iter()
            .filter(|reference| reference.resolved.is_some())
            .map(|reference| (reference.span.start_offset(), reference))
            .collect();
        let mut found = Vec::new();
        self.collect(root, &resolved, &mut found);
        found
    }
}
