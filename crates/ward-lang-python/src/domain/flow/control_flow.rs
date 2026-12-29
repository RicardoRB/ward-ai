//! Lowers a Python file to one control-flow graph for the module and one for each definition.

use super::super::syntax::{children, first_of_kind, text, tokens};
use super::charset;
use super::declarations::{declared_names, has_star_import};
use super::facts::{
    FileFacts, NeverFacts, callee_aliases, declared_never, enum_classes, imported_enums,
    inner_aliases, test_cases, top_level_functions,
};
use super::imports::{self, module_name};
use super::literals;
use super::lowering::Lowering;
use super::never;
use super::params::{Parameters, decorators_of};
use super::project::{FactEntries, ProjectFiles};
use std::collections::BTreeSet;
use std::collections::HashSet;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{
    AnalysisFinding, AnalysisSeverity, ControlFlowGraph, FindingDetail, SourceUnit, Span,
    SyntaxNode,
};
use ward_analysis_api::domain::port::{ControlFlowLowering, ControlFlowResult, ProjectContext};

const MODULE: &str = "<module>";
const VARIADIC: &str = "(*)";
const SELF_NEVER: [&str; 2] = ["self.fail", "self.skipTest"];

/// The control-flow lowering of Python.
#[derive(Clone, Debug, Default)]
pub struct PythonControlFlow {
    /// How the facts of the files are kept between runs.
    entries: Option<Arc<dyn FactEntries>>,
    project_enums: BTreeSet<String>,
    project_never: BTreeSet<String>,
}

impl PythonControlFlow {
    /// The same lowering, keeping the facts of the files in the cache of a run as `entries` says.
    /// Without it nothing is read from or written to the cache.
    #[must_use]
    pub fn with_fact_entries(mut self, entries: Arc<dyn FactEntries>) -> Self {
        self.entries = Some(entries);
        self
    }
}

impl ControlFlowLowering for PythonControlFlow {
    fn lower(&self, unit: &SourceUnit, tree: &SyntaxNode) -> ControlFlowResult {
        let mut graphs = Vec::new();
        let mut failures = Vec::new();
        let facts = file_facts(unit, tree, &self.project_enums, &self.project_never);
        let module = body(MODULE, tree, &Parameters::default(), tree.span, &facts);
        keep(module, &mut graphs, &mut failures);
        let mut definitions = Vec::new();
        collect_definitions(tree, &mut definitions, &facts, &[], false);
        for graph in definitions {
            keep(graph, &mut graphs, &mut failures);
        }
        ControlFlowResult { graphs, failures }
    }

    fn for_project(&self, project: &ProjectContext) -> Option<Arc<dyn ControlFlowLowering>> {
        let mut files = ProjectFiles::load(project, self.entries.as_deref());
        let lowering = Self {
            entries: self.entries.clone(),
            project_enums: files.enums(),
            project_never: files.never_returning(),
        };
        files.save("flow");
        Some(Arc::new(lowering))
    }

    fn project_digest(&self) -> String {
        let enums = self.project_enums.iter().cloned().collect::<Vec<_>>();
        let never = self.project_never.iter().cloned().collect::<Vec<_>>();
        format!("{}\nnever\n{}", enums.join("\n"), never.join("\n"))
    }
}

fn keep(
    graph: Result<ControlFlowGraph, ward_analysis_api::domain::error::InvalidArgument>,
    graphs: &mut Vec<ControlFlowGraph>,
    failures: &mut Vec<AnalysisFinding>,
) {
    match graph {
        Ok(found) => graphs.push(found),
        Err(error) => failures.extend(AnalysisFinding::new(
            FindingDetail {
                rule_id: "control-flow".to_owned(),
                severity: AnalysisSeverity::Error,
                message: error.to_string(),
            },
            None,
            None,
        )),
    }
}

fn file_facts(
    unit: &SourceUnit,
    tree: &SyntaxNode,
    project_enums: &BTreeSet<String>,
    project_never: &BTreeSet<String>,
) -> FileFacts {
    let imports = imports::of(tree, None);
    let patterns = charset::compiled(tree, &imports);
    let project_imports = imports::of(tree, Some(unit.path()));
    let enums = imported_enums(&project_imports, project_enums, enum_classes(tree));
    let owner = module_name(unit.path()).map_or_else(String::new, |module| format!("{module}#"));
    let mut collections = literals::of(tree);
    collections.extend(literals::fixed_calls(tree, &collections));
    let mut facts = FileFacts {
        imports,
        collections,
        owner,
        functions: top_level_functions(tree),
        never: NeverFacts {
            local: declared_never(tree, &project_imports),
            awaited: HashSet::new(),
            shadowed: HashSet::new(),
            callables: project_never.iter().cloned().collect(),
            test_cases: test_cases(tree, &project_imports, &HashSet::new()),
            imports: project_imports,
        },
        aliases: callee_aliases(tree),
        enums,
        patterns,
    };
    never::infer(tree, &mut facts);
    facts
}

type Built = Result<ControlFlowGraph, ward_analysis_api::domain::error::InvalidArgument>;

fn collect_definitions(
    node: &SyntaxNode,
    out: &mut Vec<Built>,
    facts: &FileFacts,
    decorators: &[&SyntaxNode],
    test_case: bool,
) {
    let inherited: Vec<&SyntaxNode> = if node.kind == "decorated" {
        decorators_of(node)
    } else {
        decorators.to_vec()
    };
    for child in &node.children {
        let inside = if child.kind == "classdef" {
            is_test_case(child, facts)
        } else {
            test_case
        };
        let hiding = (child.kind == "funcdef" || child.kind == "classdef")
            .then(|| facts.shadowing(never::function_bindings(child)));
        if let Some(own) = &hiding {
            let scoped = if test_case {
                own.plus_never(&SELF_NEVER)
            } else {
                own.clone()
            };
            out.push(definition(child, &scoped, &inherited));
        }
        // a function's names hide the file's in its nested functions; a class's do not
        let visible = hiding
            .as_ref()
            .filter(|_| child.kind == "funcdef")
            .unwrap_or(facts);
        let passed: &[&SyntaxNode] = if child.kind == "funcdef" {
            &[]
        } else {
            &inherited
        };
        collect_definitions(child, out, visible, passed, inside);
    }
}

fn is_test_case(definition: &SyntaxNode, facts: &FileFacts) -> bool {
    first_of_kind(definition, "name")
        .and_then(|name| tokens(name).first().map(|token| text(token).to_owned()))
        .is_some_and(|name| facts.never.test_cases.contains(&name))
}

fn definition(definition: &SyntaxNode, facts: &FileFacts, decorators: &[&SyntaxNode]) -> Built {
    let Some(block) = children(definition, "block").first().copied() else {
        return body(
            MODULE,
            definition,
            &Parameters::default(),
            definition.span,
            facts,
        );
    };
    let parameters = Parameters::of(definition, decorators, &facts.enums);
    let mut usable = facts.collections.clone();
    for access in &parameters.accesses {
        usable.remove(access.name.as_str());
    }
    let aliases = inner_aliases(definition, &facts.aliases);
    let name = first_of_kind(definition, "name")
        .and_then(|name| tokens(name).first().map(|token| text(token).to_owned()))
        .unwrap_or_else(|| MODULE.to_owned());
    let suffix = if is_variadic(definition) {
        VARIADIC
    } else {
        ""
    };
    body(
        &format!("{}{name}{suffix}", facts.owner),
        block,
        &parameters,
        definition.span,
        &facts.with(usable, aliases),
    )
}

fn is_variadic(definition: &SyntaxNode) -> bool {
    definition
        .children
        .iter()
        .filter(|child| child.kind != "block")
        .flat_map(|child| tokens(child))
        .any(|token| matches!(text(token), "*" | "**"))
}

fn body(
    name: &str,
    block: &SyntaxNode,
    parameters: &Parameters,
    span: Span,
    facts: &FileFacts,
) -> Built {
    Lowering::new(declared_names(block), !has_star_import(block), facts)
        .lower(name, block, parameters, span)
}
