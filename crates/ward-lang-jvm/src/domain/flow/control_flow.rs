//! Lowers a Java file to one control-flow graph for each method, constructor, initializer and
//! lambda, and one marker graph for each supertype a type names.

use super::accesses::Accesses;
use super::fields::of;
use super::guards::{Guards, string_constants};
use super::lowering::BodyLowering;
use super::sites::{FieldFacts, JavaSites};
use super::syntax::{all_of, child_of, first_of, parts, text};
use super::types::TypeNames;
use std::collections::HashSet;
use std::rc::Rc;
use ward_analysis_api::domain::ir::{
    AnalysisFinding, AnalysisSeverity, BasicBlock, ControlFlowGraph, FindingDetail, SourceUnit,
    SyntaxNode,
};
use ward_analysis_api::domain::port::{ControlFlowLowering, ControlFlowResult};

/// The mark of the graph that records a supertype.
pub const SUPERTYPE_MARK: &str = "ward:super:";
const TYPES: [&str; 4] = [
    "classDeclaration",
    "interfaceDeclaration",
    "enumDeclaration",
    "recordDeclaration",
];

/// The control-flow lowering of Java.
#[derive(Clone, Copy, Debug, Default)]
pub struct JavaControlFlow;

impl ControlFlowLowering for JavaControlFlow {
    fn lower(&self, unit: &SourceUnit, tree: &SyntaxNode) -> ControlFlowResult {
        let mut collector = Collector {
            unit,
            types: Rc::new(TypeNames::of(tree)),
            graphs: Vec::new(),
            failures: Vec::new(),
        };
        collector.visit(tree, "", &Fields::outside_types(tree));
        ControlFlowResult {
            graphs: collector.graphs,
            failures: collector.failures,
        }
    }
}

/// The `Type.NAME` of the string constants that the types of the file declare.
fn constants(node: &SyntaxNode) -> HashSet<String> {
    let mut found = HashSet::new();
    if TYPES.contains(&node.kind.as_str()) {
        let name = first_of(&parts(node), "identifier")
            .map(text)
            .unwrap_or_default();
        found.extend(string_constants(&name, &of(node)));
    }
    for child in &node.children {
        found.extend(constants(child));
    }
    found
}

/// What the bodies of a type read of its fields and of those of its enclosing types. It is made
/// once for each type and shared by its bodies, so a type with many methods and many constants
/// does not read every constant again for every method.
struct Fields {
    facts: Rc<FieldFacts>,
    guards: Rc<Guards>,
}

impl Fields {
    fn outside_types(tree: &SyntaxNode) -> Self {
        Self {
            facts: Rc::default(),
            guards: Rc::new(Guards::outside_types(constants(tree))),
        }
    }

    fn of_type(&self, type_node: &SyntaxNode, types: &TypeNames) -> Self {
        let declared = of(type_node);
        Self {
            facts: Rc::new(self.facts.of_type(&declared, types)),
            guards: Rc::new(self.guards.of_type(&declared)),
        }
    }
}

struct Collector<'a> {
    unit: &'a SourceUnit,
    types: Rc<TypeNames>,
    graphs: Vec<ControlFlowGraph>,
    failures: Vec<AnalysisFinding>,
}

/// Walking the tree to find bodies.
impl Collector<'_> {
    /// Only a type declaration adds fields and a scope; every other node borrows those of its
    /// type, so the fields are not read once per node.
    fn visit(&mut self, node: &SyntaxNode, owner: &str, outer: &Fields) {
        if TYPES.contains(&node.kind.as_str()) {
            let scope = self.type_scope(node, owner);
            let fields = outer.of_type(node, &self.types);
            self.lower_body(node, &scope, &fields);
            self.supertypes(node, &scope);
            self.visit_children(node, &scope, &fields);
        } else {
            self.lower_body(node, owner, outer);
            self.visit_children(node, owner, outer);
        }
    }

    fn visit_children(&mut self, node: &SyntaxNode, scope: &str, fields: &Fields) {
        for child in &node.children {
            self.visit(child, scope, fields);
        }
    }

    fn failed(&mut self, name: &str, node: &SyntaxNode, reason: &str) {
        let detail = FindingDetail {
            rule_id: "control-flow".to_owned(),
            severity: AnalysisSeverity::Warning,
            message: format!("control flow not lowered for {name}: {reason}"),
        };
        let position = Some((node.span.start_line(), node.span.start_column()));
        self.failures.extend(AnalysisFinding::new(
            detail,
            Some(self.unit.path().to_owned()),
            position,
        ));
    }

    fn type_scope(&self, node: &SyntaxNode, owner: &str) -> String {
        let name = first_of(&parts(node), "identifier")
            .map(text)
            .unwrap_or_default();
        if !owner.is_empty() {
            return format!("{owner}.{name}");
        }
        let package = self.types.package_name();
        if package.is_empty() {
            name
        } else {
            format!("{package}:{name}")
        }
    }

    fn supertypes(&mut self, declaration: &SyntaxNode, scope: &str) {
        let mut listed = false;
        for part in parts(declaration) {
            let written = text(part);
            if written == "extends" || written == "implements" {
                listed = true;
            } else if listed {
                listed = false;
                for name in supertype_names(part)
                    .iter()
                    .filter_map(|n| self.types.resolve(n))
                {
                    self.graphs.extend(marker(scope, &name, declaration));
                }
            }
        }
    }
}

/// Lowering each kind of body.
impl Collector<'_> {
    fn lower_body(&mut self, node: &SyntaxNode, scope: &str, fields: &Fields) {
        match node.kind.as_str() {
            "methodDeclaration" => self.lower_method(node, scope, fields),
            "constructorDeclaration" => self.lower_constructor(node, scope, fields),
            "classBodyDeclaration" => self.lower_initializer(node, scope, fields),
            "lambdaExpression" => self.lower_lambda(node, fields),
            _ => {}
        }
    }

    fn lower_method(&mut self, node: &SyntaxNode, scope: &str, fields: &Fields) {
        let inner = parts(node);
        let Some(block) = first_of(&inner, "methodBody").and_then(|body| child_of(body, "block"))
        else {
            return;
        };
        let name = first_of(&inner, "identifier").map(text).unwrap_or_default();
        let label = format!("{scope}#{name}({})", parameter_count(node));
        self.lower(&label, first_of(&inner, "formalParameters"), block, fields);
    }

    fn lower_constructor(&mut self, node: &SyntaxNode, scope: &str, fields: &Fields) {
        let Some(block) = child_of(node, "block") else {
            return;
        };
        let label = format!("{scope}#<init>({})", parameter_count(node));
        self.lower(&label, child_of(node, "formalParameters"), block, fields);
    }

    fn lower_initializer(&mut self, node: &SyntaxNode, scope: &str, fields: &Fields) {
        let Some(block) = child_of(node, "block") else {
            return;
        };
        let is_static = parts(node).into_iter().any(|part| text(part) == "static");
        let label = format!(
            "{scope}{}",
            if is_static {
                "#<clinit>(0)"
            } else {
                "#<init>(0)"
            }
        );
        self.lower(&label, None, block, fields);
    }

    fn lower_lambda(&mut self, node: &SyntaxNode, fields: &Fields) {
        let Some(body) =
            child_of(node, "lambdaBody").and_then(|b| parts(b).first().copied().cloned())
        else {
            return;
        };
        let span = body.span;
        let label = format!("<lambda>@{}:{}", span.start_line(), span.start_column());
        self.lower(&label, child_of(node, "lambdaParameters"), &body, fields);
    }

    fn lower(
        &mut self,
        name: &str,
        parameters: Option<&SyntaxNode>,
        node: &SyntaxNode,
        fields: &Fields,
    ) {
        let accesses = Accesses::new();
        let sites = Rc::new(JavaSites::new(
            Rc::clone(&self.types),
            Rc::clone(&accesses),
            Rc::clone(&fields.facts),
        ));
        sites.shadowed_by(&[parameters, Some(node)]);
        sites.json_response(super::responses::is_json(node));
        match BodyLowering::new(accesses, sites, Rc::clone(&fields.guards))
            .lower(name, parameters, node, node.span)
        {
            Ok(graph) => self.graphs.push(graph),
            Err(reason) => self.failed(name, node, &reason),
        }
    }
}

fn supertype_names(part: &SyntaxNode) -> Vec<String> {
    match part.kind.as_str() {
        "typeType" => vec![text(part)],
        "typeList" => all_of(&parts(part), "typeType")
            .into_iter()
            .map(text)
            .collect(),
        _ => Vec::new(),
    }
}

fn marker(scope: &str, supertype: &str, declaration: &SyntaxNode) -> Option<ControlFlowGraph> {
    let blocks = vec![
        BasicBlock::plain(0, Vec::new(), Vec::new()),
        BasicBlock::plain(1, Vec::new(), Vec::new()),
    ];
    ControlFlowGraph::new(
        format!("{scope}#{SUPERTYPE_MARK}{supertype}"),
        declaration.span,
        blocks,
        0,
        1,
    )
    .ok()
}

fn parameter_count(node: &SyntaxNode) -> usize {
    child_of(node, "formalParameters").map_or(0, count_parameters)
}

fn count_parameters(formals: &SyntaxNode) -> usize {
    parts(formals)
        .into_iter()
        .map(|part| match part.kind.as_str() {
            "formalParameter" => 1,
            "formalParameterList" => count_parameters(part),
            _ => 0,
        })
        .sum()
}
