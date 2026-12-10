//! The calls that never return, as `NodeNeverCalls` and `NodeProjectNever` find them: a bare call
//! statement of a function that the file, or another file of the project, declares with the return
//! type `never`. A method is not looked up.

use super::imports::NodeImports;
use super::names::module_of;
use super::syntax::{first_identifier, unwrap};
use crate::domain::syntax::{first_of, parts, text};
use std::collections::BTreeSet;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SyntaxNode};
use ward_analysis_api::domain::port::ProjectContext;
use ward_analysis_engine::domain::regex::JavaRegex;

static NAME: LazyLock<JavaRegex> =
    LazyLock::new(|| JavaRegex::new("[A-Za-z_$][\\w$]*").expect("the name pattern"));
static MENTIONS: LazyLock<JavaRegex> =
    LazyLock::new(|| JavaRegex::new(":\\s*never\\b").expect("the never pattern"));

/// The never-returning functions of a file and of its project.
#[derive(Debug, Clone, Default)]
pub(super) struct NeverCalls {
    local: BTreeSet<String>,
    project: BTreeSet<String>,
}

impl NeverCalls {
    /// The calls of a file whose never-returning functions are those of `tree` and `project`.
    pub(super) fn of(tree: &SyntaxNode, project: &BTreeSet<String>) -> Self {
        Self {
            local: declared(tree),
            project: project.clone(),
        }
    }

    /// Whether an expression statement is a call of a function that never returns.
    pub(super) fn is_never_call(&self, statement: &SyntaxNode, imports: &NodeImports) -> bool {
        if self.local.is_empty() && self.project.is_empty() {
            return false;
        }
        let expressions = parts(statement);
        let Some(first) = expressions.first() else {
            return false;
        };
        let call = parts(unwrap(first));
        call.len() == 2 && call[1].kind == "arguments" && self.calls_never(&text(call[0]), imports)
    }

    fn calls_never(&self, callee: &str, imports: &NodeImports) -> bool {
        if NAME.is_whole_match(callee) {
            let imported = imports.type_of(callee);
            return self.local.contains(callee)
                || imported.is_some_and(|name| self.project.contains(name));
        }
        let Some(dot) = callee.find('.') else {
            return false;
        };
        let (receiver, member) = (&callee[..dot], &callee[dot + 1..]);
        NAME.is_whole_match(member)
            && imports.is_project_module(receiver)
            && imports
                .module_of(receiver)
                .is_some_and(|module| self.project.contains(&format!("{module}.{member}")))
    }
}

/// The names of the functions declared in the file, outside any block, that return `never`.
pub(super) fn declared(tree: &SyntaxNode) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    collect(tree, &mut names);
    names
}

fn collect(node: &SyntaxNode, names: &mut BTreeSet<String>) {
    match node.kind.as_str() {
        "functionDeclaration" => {
            let inner = parts(node);
            if returns_never(first_of(&inner, "callSignature")) {
                names.extend(first_of(&inner, "identifier").map(text));
            }
        }
        "variableDeclaration" => {
            if returns_never(first_arrow(node)) {
                names.extend(first_identifier(node).map(text));
            }
        }
        "block" | "classDeclaration" => {}
        _ => {
            for child in &node.children {
                collect(child, names);
            }
        }
    }
}

fn returns_never(signature: Option<&SyntaxNode>) -> bool {
    signature
        .and_then(|signature| first_of(&parts(signature), "typeAnnotation"))
        .is_some_and(|annotation| text(annotation) == ":never")
}

fn first_arrow(variable: &SyntaxNode) -> Option<&SyntaxNode> {
    let mut node = parts(variable).last().copied();
    while let Some(current) = node {
        if current.kind == "arrowFunctionDeclaration" {
            return Some(current);
        }
        let inner = parts(current);
        node = if inner.len() == 1 {
            Some(inner[0])
        } else {
            None
        };
    }
    None
}

/// The `module.name` of every never-returning function of the TypeScript and JavaScript files of
/// `project`. Only a file whose text has a `: never` return type is parsed.
pub(super) fn project_never(project: &ProjectContext) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for unit in &project.units {
        let script = matches!(
            unit.language(),
            AnalysisLanguage::TypeScript | AnalysisLanguage::JavaScript
        );
        if !script || !MENTIONS.is_match(unit.text()) {
            continue;
        }
        let parsed = project.frontend.parse(unit);
        if !parsed.diagnostics.is_empty() {
            continue;
        }
        let module = module_of(unit.path());
        names.extend(
            declared(&parsed.tree)
                .into_iter()
                .map(|name| format!("{module}.{name}")),
        );
    }
    names
}
