//! The check of modules that mix React components with other exports, which Fast Refresh cannot
//! reload. A name is a component when it is written in PascalCase.

use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, leaf_text, leaves, text, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

const ELEMENT: &str = "sourceElement";
const DECLARATOR: &str = "variableDeclaration";
const SINGLE: &str = "singleExpression";

/// The messages and options of the check.
#[derive(Debug, Clone)]
pub struct ComponentExportsCheck {
    /// Whether an exported constant of a literal may sit next to components.
    pub allow_constant_export: bool,
    /// The export names that are always allowed.
    pub allow_export_names: BTreeSet<String>,
    /// The message for a non-component exported with components.
    pub mixed_message: String,
    /// The message for a component that is not exported, in a module that exports others.
    pub local_message: String,
    /// The message for a component that is not exported, in a module without components.
    pub unexported_message: String,
}

struct Export {
    name: String,
    span: Span,
    component: bool,
    constant: bool,
}

fn is_component_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_uppercase()) && name.chars().any(|c| c.is_ascii_lowercase())
}

fn child<'t>(node: &'t SyntaxNode, kind: &str) -> Option<&'t SyntaxNode> {
    node.children.iter().find(|part| part.kind == kind)
}

fn is_literal(value: &SyntaxNode) -> bool {
    let tokens = leaves(value);
    matches!(tokens.as_slice(), [only] if matches!(only.kind.as_str(), "DecimalLiteral" | "StringLiteral" | "BooleanLiteral" | "'true'" | "'false'" | "HexIntegerLiteral"))
}

/// What a declaration statement declares: the name, its span, whether it is a component and
/// whether its value is a literal.
fn declared(statement: &SyntaxNode) -> Vec<Export> {
    let named = |name: &SyntaxNode, component: bool, constant: bool| Export {
        name: text(name),
        span: name.span,
        component: component && is_component_name(&text(name)),
        constant,
    };
    let mut found = Vec::new();
    for visit in visits(statement, &|kind| matches!(kind, DECLARATOR | "functionDeclaration" | "classDeclaration")) {
        let node = visit.node;
        if node.kind == DECLARATOR {
            let Some(name) = node.children.first().filter(|part| matches!(part.kind.as_str(), "identifierOrKeyWord" | "assignable")) else { continue };
            if child(name, "objectLiteral").is_some() || child(name, "arrayLiteral").is_some() {
                continue;
            }
            let value = node.children.last().filter(|last| last.kind == SINGLE);
            let constant = value.is_some_and(is_literal);
            found.push(named(name, !constant, constant));
        } else if let Some(name) = child(node, "identifier") {
            found.push(named(name, true, false));
        }
    }
    found
}

/// The names `export { a, b as C }` and `export default x` expose, and the local names they use.
fn export_list(statement: &SyntaxNode, exports: &mut Vec<Export>, used: &mut BTreeSet<String>) {
    if let Some(block) = child(statement, "exportFromBlock") {
        if child(block, "importFrom").is_some() {
            return;
        }
        for item in visits(block, &|kind| kind == "exportAliasName") {
            let names: Vec<&SyntaxNode> = item.node.children.iter().filter(|part| part.kind == "moduleExportName").collect();
            let Some(local) = names.first() else { continue };
            let shown = names.last().unwrap_or(local);
            used.insert(text(local));
            exports.push(Export { name: text(shown), span: shown.span, component: is_component_name(&text(shown)), constant: false });
        }
        return;
    }
    if child(statement, "'default'").is_none() {
        // `export const x = 1;` where the tree holds the declaration inside the export statement
        if let Some(declaration) = child(statement, "declaration") {
            exports.extend(declared(declaration));
        }
        return;
    }
    if let Some(function) = child(statement, "declaration") {
        exports.extend(declared(function).into_iter().map(|export| Export { component: true, ..export }));
    } else if let Some(value) = child(statement, SINGLE) {
        let names: BTreeSet<String> = leaves(value).iter().filter(|token| token.kind == "Identifier").map(|token| leaf_text(token).to_owned()).collect();
        used.extend(names);
    }
}

fn has_jsx(root: &SyntaxNode) -> bool {
    !visits(root, &|kind| kind == "jsxElement").is_empty()
}

impl ComponentExportsCheck {
    fn allowed(&self, export: &Export) -> bool {
        self.allow_export_names.contains(&export.name) || (self.allow_constant_export && export.constant)
    }
}

impl RuleCheck for ComponentExportsCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        if !has_jsx(root) {
            return Vec::new();
        }
        let (mut exports, mut locals, mut used) = (Vec::new(), Vec::new(), BTreeSet::new());
        for visit in visits(root, &|kind| kind == ELEMENT) {
            let element = visit.node;
            let Some(statement) = child(element, "statement") else { continue };
            if child(element, "'export'").is_some() {
                exports.extend(declared(statement));
            } else if let Some(export) = child(statement, "exportStatement") {
                export_list(export, &mut exports, &mut used);
            } else {
                locals.extend(declared(statement).into_iter().filter(|local| local.component));
            }
        }
        let has_component = exports.iter().any(|export| export.component);
        if has_component {
            return exports
                .iter()
                .filter(|export| !export.component && !self.allowed(export))
                .map(|export| RuleMatch::at(export.span, self.mixed_message.replace("{value}", &export.name)))
                .collect();
        }
        let others = exports.iter().any(|export| !self.allowed(export));
        locals
            .iter()
            .filter(|local| !used.contains(&local.name))
            .map(|local| {
                let message = if others { &self.local_message } else { &self.unexported_message };
                RuleMatch::at(local.span, message.replace("{value}", &local.name))
            })
            .collect()
    }
}
