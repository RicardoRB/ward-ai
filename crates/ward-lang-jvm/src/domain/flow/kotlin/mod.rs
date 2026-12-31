//! The control flow of Kotlin: one graph for each function, constructor, initializer and
//! property body, with the variable accesses and the sites of its nodes, as the data-flow rules
//! read them.

mod accesses;
mod asserting;
mod calls;
mod constructs;
mod equality;
mod file_types;
mod guards;
mod lowering;
mod project;
mod sites;
mod syntax;
mod this_reads;
mod view;

use self::asserting::Asserting;
use self::calls::receiver_of;
use self::file_types::{FileTypes, type_names};
use self::lowering::Lowering;
use self::project::KotlinProjectFlow;
use self::sites::Sites;
use self::syntax::{between, child, parts, text, token_text};
use self::view::View;
use super::types::TypeNames;
use crate::domain::kotlin_scopes::KotlinScopes;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{
    AccessKind, AnalysisFinding, AnalysisSeverity, FindingDetail, SourceUnit, Span, SyntaxNode,
    VariableAccess,
};
use ward_analysis_api::domain::port::{BuiltinNames, ControlFlowLowering, ControlFlowResult, ProjectContext, ScopeAnalysis};
use ward_analysis_api::domain::scope::UnitScopes;

const TYPES: [&str; 3] = ["classDeclaration", "objectDeclaration", "companionObject"];
const BODIES: [&str; 8] = [
    "functionDeclaration",
    "secondaryConstructor",
    "anonymousInitializer",
    "classDeclaration",
    "objectDeclaration",
    "objectLiteral",
    "companionObject",
    "typeAlias",
];

/// The control-flow lowering of Kotlin.
#[derive(Clone, Copy, Debug, Default)]
pub struct KotlinControlFlow;

/// No builtin names: the lowering reads only the locals the scopes resolve.
struct NoBuiltins;

impl BuiltinNames for NoBuiltins {
    fn of(&self, _environments: &BTreeSet<String>) -> BTreeSet<String> {
        BTreeSet::new()
    }
}

impl ControlFlowLowering for KotlinControlFlow {
    fn lower(&self, unit: &SourceUnit, tree: &SyntaxNode) -> ControlFlowResult {
        lower_file(unit, tree, &Asserting::default())
    }

    fn for_project(&self, project: &ProjectContext) -> Option<Arc<dyn ControlFlowLowering>> {
        Some(Arc::new(KotlinProjectFlow::of(project)))
    }
}

/// The graphs of `unit`; `asserting` is what the other files of the project declare.
fn lower_file(unit: &SourceUnit, tree: &SyntaxNode, asserting: &Asserting) -> ControlFlowResult {
    let scopes = KotlinScopes::new(Arc::new(NoBuiltins)).analyze(unit, tree);
    let mut write_ends = HashMap::new();
    accesses::write_ends(tree, &mut write_ends);
    let types = Rc::new(type_names(tree));
    let file_types = Rc::new(FileTypes::of(tree, &types, asserting));
    let mut collector = Collector {
        unit,
        scopes,
        types,
        write_ends: Rc::new(write_ends),
        functions: this_reads::functions(tree),
        file_types,
        result: ControlFlowResult {
            graphs: Vec::new(),
            failures: Vec::new(),
        },
    };
    collector.visit(tree, "", false);
    collector.result
}

struct Collector<'a> {
    unit: &'a SourceUnit,
    scopes: Arc<UnitScopes>,
    types: Rc<TypeNames>,
    write_ends: Rc<HashMap<usize, usize>>,
    functions: HashSet<String>,
    file_types: Rc<FileTypes>,
    result: ControlFlowResult,
}

/// One body to lower: what owns it, its parameters, the body, and an extension receiver.
struct Body<'a> {
    owner: &'a SyntaxNode,
    parameters: Option<&'a SyntaxNode>,
    body: Option<&'a SyntaxNode>,
    receiver: Option<Span>,
}

impl Collector<'_> {
    fn visit(&mut self, node: &SyntaxNode, owner: &str, inside_body: bool) {
        let is_type = TYPES.contains(&node.kind.as_str());
        let scope = if is_type {
            type_scope(node, owner)
        } else {
            owner.to_owned()
        };
        match node.kind.as_str() {
            "functionDeclaration" => self.function(node, &scope),
            "secondaryConstructor" => {
                let body = Body {
                    owner: node,
                    parameters: child(node, "functionValueParameters"),
                    body: child(node, "block"),
                    receiver: None,
                };
                self.lower(&format!("{scope}#<init>"), &body);
            }
            "anonymousInitializer" => {
                let body = Body {
                    owner: node,
                    parameters: None,
                    body: child(node, "block"),
                    receiver: None,
                };
                self.lower(&format!("{scope}#<init>(0)"), &body);
            }
            "propertyDeclaration" if !inside_body => self.property(node, &scope),
            _ => {}
        }
        let inside = !is_type && (inside_body || is_body(node));
        for child in &node.children {
            self.visit(child, &scope, inside);
        }
    }

    fn function(&mut self, node: &SyntaxNode, scope: &str) {
        let Some(body) = child(node, "functionBody") else {
            return;
        };
        let name = child(node, "identifier").map_or_else(|| "<anonymous>".to_owned(), text);
        let lowered = Body {
            owner: node,
            parameters: child(node, "functionValueParameters"),
            body: Some(child(body, "block").unwrap_or(body)),
            receiver: receiver_of(node),
        };
        self.lower(&format!("{scope}#{name}"), &lowered);
    }

    fn property(&mut self, node: &SyntaxNode, scope: &str) {
        for (name, owner, body) in property_bodies(node) {
            let lowered = Body {
                owner,
                parameters: None,
                body: Some(&body),
                receiver: None,
            };
            self.lower(&format!("{scope}#{name}"), &lowered);
        }
    }

    fn lower(&mut self, base: &str, body: &Body<'_>) {
        let receivers = usize::from(body.receiver.is_some());
        let name = if base.ends_with("(0)") {
            base.to_owned()
        } else {
            format!("{base}({})", accesses::parameter_count(body.parameters) + receivers)
        };
        let span = body.owner.span;
        let view = Rc::new(RefCell::new(View::default()));
        let implicit = this_reads::of(body.owner, &self.functions);
        let found = accesses::Accesses::new(
            Arc::clone(&self.scopes),
            span,
            nested(body.owner),
            (Rc::clone(&self.write_ends), implicit),
            Rc::clone(&view),
        );
        let mut entry: Vec<VariableAccess> = body
            .receiver
            .map(|written| VariableAccess {
                name: this_reads::THIS.into(),
                kind: AccessKind::Parameter,
                span: written,
                declaration: written,
            })
            .into_iter()
            .collect();
        if let Some(parameters) = body.parameters {
            entry.extend(accesses::parameters(&self.scopes, parameters.span));
        }
        let sites = Sites::new(Rc::clone(&self.types), Rc::clone(&view), Rc::clone(&self.file_types));
        let lowering = Lowering::new(
            Rc::new(found),
            Rc::new(sites),
            view,
            Rc::clone(&self.file_types),
        );
        match lowering.lower(&name, entry, body.parameters, body.body, span) {
            Ok(graph) => self.result.graphs.push(graph),
            Err(reason) => self.failed(&name, body.owner, &reason),
        }
    }

    fn failed(&mut self, name: &str, node: &SyntaxNode, reason: &str) {
        let detail = FindingDetail {
            rule_id: "control-flow".to_owned(),
            severity: AnalysisSeverity::Warning,
            message: format!("control flow not lowered for {name}: {reason}"),
        };
        let position = Some((node.span.start_line(), node.span.start_column()));
        self.result.failures.extend(AnalysisFinding::new(
            detail,
            Some(self.unit.path().to_owned()),
            position,
        ));
    }
}

fn is_body(node: &SyntaxNode) -> bool {
    matches!(
        node.kind.as_str(),
        "functionDeclaration" | "secondaryConstructor" | "anonymousInitializer" | "objectLiteral"
    )
}

fn type_scope(node: &SyntaxNode, owner: &str) -> String {
    let written = child(node, "simpleIdentifier").map_or_else(|| "Companion".to_owned(), text);
    if owner.is_empty() {
        written
    } else {
        format!("{owner}.{written}")
    }
}

fn nested(owner: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    owner.children.iter().for_each(|child| collect_nested(child, &mut found));
    found
}

fn collect_nested(node: &SyntaxNode, found: &mut Vec<Span>) {
    if BODIES.contains(&node.kind.as_str()) {
        found.push(node.span);
    } else {
        node.children.iter().for_each(|child| collect_nested(child, found));
    }
}

/// The bodies of a property: its initializer or delegate, and its getter and setter.
fn property_bodies(property: &SyntaxNode) -> Vec<(String, &SyntaxNode, SyntaxNode)> {
    let name = child(property, "variableDeclaration")
        .and_then(|variable| child(variable, "simpleIdentifier"))
        .map_or_else(|| "<destructured>".to_owned(), text);
    let inner = parts(property);
    let mut found = Vec::new();
    for (index, part) in inner.iter().enumerate() {
        if is_initializer(&inner, index) {
            found.push((format!("<prop:{name}>"), property, value_body(part, inner[index + 1])));
        } else if part.kind == "getter" {
            accessor(part, &format!("<get:{name}>"), &mut found);
        } else if part.kind == "setter"
            && let Some(body) = child(part, "functionBody")
        {
            let block = child(body, "block").unwrap_or(body);
            found.push((format!("<set:{name}>"), *part, block.clone()));
        }
    }
    found
}

fn is_initializer(inner: &[&SyntaxNode], index: usize) -> bool {
    let token = token_text(inner[index]);
    (token == "=" || token == "by") && inner.get(index + 1).is_some_and(|next| next.kind == "expression")
}

fn accessor<'a>(getter: &'a SyntaxNode, name: &str, found: &mut Vec<(String, &'a SyntaxNode, SyntaxNode)>) {
    if let Some(block) = child(getter, "block") {
        found.push((name.to_owned(), getter, block.clone()));
        return;
    }
    let inner = parts(getter);
    for index in 0..inner.len().saturating_sub(1) {
        if is_initializer(&inner, index) {
            found.push((name.to_owned(), getter, value_body(inner[index], inner[index + 1])));
        }
    }
}

fn value_body(token: &SyntaxNode, value: &SyntaxNode) -> SyntaxNode {
    syntax::node("functionBody", between(token.span, value.span), vec![token.clone(), value.clone()])
}
