//! Lowers every function, arrow function and method of a TypeScript or JavaScript file into a
//! control-flow graph, and the top-level statements as `<module>`, as `NodeControlFlow` does. A
//! body that uses a construct the lowering does not handle is reported as a failure, and the other
//! bodies are still lowered.

use super::rewritten::rewritten_params;
use super::escaping::EscapeTables;
use super::facts::{collections, fixed_tables, module_maps, object_caches};
use super::imports::NodeImports;
use super::lowering::{Failure, FileFacts, Lowering};
use super::names::{function_name, member_name, module_of, variable_name};
use super::never::NeverCalls;
use super::project::{FactEntries, never_returning};
use super::syntax::{body, is_function, statements};
use crate::domain::syntax::{first_of, parts, text};
use std::collections::BTreeSet;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{
    AnalysisFinding, AnalysisSeverity, ControlFlowGraph, FindingDetail, SourceUnit, Span,
    SyntaxNode,
};
use ward_analysis_api::domain::port::{ControlFlowLowering, ControlFlowResult, ProjectContext};

const MODULE: &str = "<module>";

/// Nodes through which a variable's name still reaches the function it is bound to.
const NAME_CARRIERS: [&str; 5] = [
    "singleExpression",
    "expressionSequence",
    "anonymousFunction",
    "initializer",
    "objectLiteral",
];

/// Nodes that only wrap one statement or expression, which are looked through.
const WRAPPERS: [&str; 5] = [
    "statement",
    "expressionStatement",
    "expressionSequence",
    "singleExpression",
    "anonymousFunction",
];

/// Top-level statements that only declare; a file of only these has no module graph.
const DECLARATION_ONLY: [&str; 10] = [
    "functionDeclaration",
    "classDeclaration",
    "interfaceDeclaration",
    "typeAliasDeclaration",
    "enumDeclaration",
    "abstractDeclaration",
    "namespaceDeclaration",
    "importStatement",
    "importEqualsDeclaration",
    "emptyStatement_",
];

/// The control-flow lowering of TypeScript and JavaScript.
#[derive(Debug, Clone, Default)]
pub struct NodeControlFlow {
    /// How the facts of the files are kept between runs.
    entries: Option<Arc<dyn FactEntries>>,
    /// Whether no file of the project is read.
    without_project: bool,
    project_never: BTreeSet<String>,
}

impl NodeControlFlow {
    /// The lowering that knows no function of another file.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The lowering of JavaScript, which reads no file of the project. The JavaScript tree has no
    /// return type, so no file that its parser reads declares a function that never returns.
    #[must_use]
    pub fn without_project() -> Self {
        Self {
            without_project: true,
            ..Self::default()
        }
    }

    /// The same lowering, keeping the facts of the files in the cache of a run as `entries` says.
    /// Without it nothing is read from or written to the cache.
    #[must_use]
    pub fn with_fact_entries(mut self, entries: Arc<dyn FactEntries>) -> Self {
        self.entries = Some(entries);
        self
    }
}

impl ControlFlowLowering for NodeControlFlow {
    fn lower(&self, unit: &SourceUnit, tree: &SyntaxNode) -> ControlFlowResult {
        let mut collector = Collector::new(unit, tree, &self.project_never);
        if tree.kind == "program" && has_top_level_code(tree) {
            collector.lower_module(tree);
        }
        collector.visit(tree, None, false);
        ControlFlowResult {
            graphs: collector.graphs,
            failures: collector.failures,
        }
    }

    fn for_project(&self, project: &ProjectContext) -> Option<Arc<dyn ControlFlowLowering>> {
        if self.without_project {
            return None;
        }
        Some(Arc::new(Self {
            entries: self.entries.clone(),
            without_project: false,
            project_never: never_returning(project, self.entries.as_deref()),
        }))
    }

    fn project_digest(&self) -> String {
        self.project_never
            .iter()
            .cloned()
            .collect::<Vec<_>>()
            .join(",")
    }
}

fn has_top_level_code(program: &SyntaxNode) -> bool {
    statements(program)
        .into_iter()
        .any(|statement| !is_declaration_only(statement))
}

/// Whether a top-level statement only declares a function or type; an expression statement that
/// is just a function counts as one.
fn is_declaration_only(statement: &SyntaxNode) -> bool {
    let mut node = statement;
    loop {
        if DECLARATION_ONLY.contains(&node.kind.as_str()) || is_function(node) {
            return true;
        }
        let significant: Vec<&SyntaxNode> = parts(node)
            .into_iter()
            .filter(|part| text(part) != ";")
            .collect();
        if !WRAPPERS.contains(&node.kind.as_str()) || significant.len() != 1 {
            return false;
        }
        node = significant[0];
    }
}

/// Walks the tree once, lowering each body and carrying a variable's name down to its function.
struct Collector<'u> {
    unit: &'u SourceUnit,
    facts: FileFacts,
    graphs: Vec<ControlFlowGraph>,
    failures: Vec<AnalysisFinding>,
}

impl<'u> Collector<'u> {
    fn new(unit: &'u SourceUnit, tree: &SyntaxNode, project: &BTreeSet<String>) -> Self {
        Self {
            unit,
            facts: FileFacts {
                imports: Arc::new(NodeImports::of(tree, unit.path())),
                tables: fixed_tables(tree),
                collections: collections(tree),
                maps: module_maps(tree),
                caches: object_caches(tree),
                never: Arc::new(NeverCalls::of(tree, project)),
                rewritten: Arc::from(rewritten_params(tree)),
                escapes: Arc::new(EscapeTables::of(tree)),
            },
            graphs: Vec::new(),
            failures: Vec::new(),
        }
    }

    fn visit(&mut self, node: &SyntaxNode, hint: Option<&str>, exported: bool) {
        let function = is_function(node);
        let child_hint = if function {
            self.lower_function(node, hint, exported);
            None
        } else if node.kind == "variableDeclaration" {
            variable_name(node)
        } else if NAME_CARRIERS.contains(&node.kind.as_str()) {
            hint.map(str::to_owned)
        } else if node.kind == "propertyAssignment" {
            member_name(node, hint)
        } else {
            None
        };
        let in_export = !function && (exported || exports(node));
        for child in &node.children {
            self.visit(child, child_hint.as_deref(), in_export);
        }
    }

    fn lower_module(&mut self, program: &SyntaxNode) {
        let lowered = Lowering::new(&self.facts).lower_statements(
            MODULE,
            None,
            &statements(program),
            program.span,
        );
        self.keep(MODULE, program.span, lowered);
    }

    fn lower_function(&mut self, function: &SyntaxNode, hint: Option<&str>, exported: bool) {
        let name = self.owned(function_name(function, hint), exported);
        let lowered = body(function).map_or_else(
            || Err("no body".to_owned()),
            |body| self.lower_body(&name, function, body),
        );
        self.keep(&name, function.span, lowered);
    }

    fn lower_body(
        &self,
        name: &str,
        function: &SyntaxNode,
        body: &SyntaxNode,
    ) -> Result<ControlFlowGraph, Failure> {
        let lowering = Lowering::new(&self.facts);
        if body.kind != "arrowFunctionBody" {
            return lowering.lower_statements(
                name,
                Some(function),
                &statements(body),
                function.span,
            );
        }
        let inner = parts(body);
        if let Some(expression) = first_of(&inner, "singleExpression") {
            return lowering.lower_expression(name, function, expression, function.span);
        }
        let all = first_of(&inner, "functionBody")
            .map(statements)
            .unwrap_or_default();
        lowering.lower_statements(name, Some(function), &all, function.span)
    }

    fn keep(&mut self, name: &str, span: Span, lowered: Result<ControlFlowGraph, Failure>) {
        match lowered {
            Ok(graph) => self.graphs.push(graph),
            Err(failure) => {
                let detail = FindingDetail {
                    rule_id: "control-flow".to_owned(),
                    severity: AnalysisSeverity::Warning,
                    message: format!("control flow not lowered for {name}: {failure}"),
                };
                self.failures.extend(AnalysisFinding::new(
                    detail,
                    Some(self.unit.path().to_owned()),
                    Some((span.start_line(), span.start_column())),
                ));
            }
        }
    }

    /// A function that the file exports is `module#name`; any other is named by its own name.
    fn owned(&self, name: String, exported: bool) -> String {
        if exported && !name.starts_with('<') {
            format!("{}#{name}", module_of(self.unit.path()))
        } else {
            name
        }
    }
}

/// An `export` keyword before a statement, or an export statement of its own.
fn exports(node: &SyntaxNode) -> bool {
    node.kind == "exportStatement"
        || node
            .children
            .first()
            .is_some_and(|first| first.kind == "'export'")
}
