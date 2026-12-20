//! A mutable value assigned in a class body, which every instance shares, except in a class whose
//! library copies the default for each instance.
use super::bodies::SCOPES;
use super::django_settings::shapes;
use super::helpers::of_kinds;
use super::resolution::annotation_name;
use crate::domain::flow::{Aliases, import_aliases, module_name, resolve_import, top_level_class_bases};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{ProjectCheck, Shape, Visit, leaves, text};
use ward_analysis_engine::domain::rule::ProjectMatch;

static MUTABLE: LazyLock<Vec<Shape>> = LazyLock::new(|| {
    shapes(&[
        "(expr_stmt NAME/^(?!__)/ '=' (atom '['|'{' ..))",
        "(expr_stmt NAME/^(?!__)/ '=' (atom_expr #list|dict|set (trailer '(' ..)))",
        "(expr_stmt NAME/^(?!__)/ (annassign ':' _ '=' (atom '['|'{' ..)))",
        "(expr_stmt NAME/^(?!__)/ (annassign ':' _ '=' (atom_expr #list|dict|set (trailer '(' ..))))",
    ])
});

/// The class attributes that a library reads as settings of the class, not as a default.
const CONFIGURATION: [&str; 1] = ["model_config"];
/// The libraries whose model classes copy a default for each instance, and those classes.
const MODEL_LIBRARIES: [&str; 3] = ["pydantic", "pydantic_settings", "sqlmodel"];
const MODELS: [&str; 5] = ["BaseModel", "RootModel", "BaseSettings", "SQLModel", "GenericModel"];
const DEPTH: usize = 32;

fn is_library_model(dotted: &str) -> bool {
    let mut parts = dotted.split('.');
    let library = parts.next().unwrap_or_default();
    MODEL_LIBRARIES.contains(&library) && dotted.rsplit('.').next().is_some_and(|name| MODELS.contains(&name))
}

/// The bases of the top-level classes of the project, by the dotted name of the class, each base
/// as its file's imports resolve it.
struct Classes(BTreeMap<String, Vec<String>>);

fn resolved_bases(written: &[String], imports: &Aliases, local: &HashMap<String, Vec<String>>, module: &str) -> Vec<String> {
    written
        .iter()
        .map(|base| {
            resolve_import(base, imports).unwrap_or_else(|| {
                let head = base.split('.').next().unwrap_or_default();
                if local.contains_key(head) { format!("{module}.{base}") } else { base.clone() }
            })
        })
        .collect()
}

impl Classes {
    fn of(trees: &BTreeMap<String, SyntaxNode>) -> Self {
        let mut classes = BTreeMap::new();
        for (path, tree) in trees {
            let module = module_name(path).unwrap_or_default();
            let imports = import_aliases(tree, Some(path));
            let local = top_level_class_bases(tree);
            for (name, written) in &local {
                classes.insert(format!("{module}.{name}"), resolved_bases(written, &imports, &local, &module));
            }
        }
        Self(classes)
    }

    /// The bases of the project class a dotted name stands for: the exact name, or the one a source
    /// folder prefixes.
    fn bases_of(&self, dotted: &str) -> Option<&Vec<String>> {
        self.0.get(dotted).or_else(|| {
            let suffix = format!(".{dotted}");
            self.0.iter().find(|(name, _)| name.ends_with(&suffix)).map(|(_, bases)| bases)
        })
    }

    fn is_model(&self, dotted: &str, seen: &mut BTreeSet<String>) -> bool {
        if is_library_model(dotted) {
            return true;
        }
        if seen.len() >= DEPTH || !seen.insert(dotted.to_owned()) {
            return false;
        }
        self.bases_of(dotted).is_some_and(|bases| bases.iter().any(|base| self.is_model(base, seen)))
    }
}

/// The written bases of a class, from its `(...)` list.
fn written_bases(class: &SyntaxNode) -> Vec<String> {
    class
        .children
        .iter()
        .find(|child| child.kind == "arglist")
        .map(|list| {
            list.children
                .iter()
                .filter(|argument| argument.kind == "argument" && argument.children.len() == 1)
                .map(|base| annotation_name(&text(base)))
                .collect()
        })
        .unwrap_or_default()
}

fn derives_from_model(class: &SyntaxNode, tree: &SyntaxNode, imports: &Aliases, module: &str, classes: &Classes) -> bool {
    let local = top_level_class_bases(tree);
    resolved_bases(&written_bases(class), imports, &local, module)
        .iter()
        .any(|base| classes.is_model(base, &mut BTreeSet::new()))
}

/// Whether the annotation of an annotated assignment names `ClassVar`, qualified or not.
fn is_class_var(statement: &SyntaxNode) -> bool {
    statement.children.iter().find(|part| part.kind == "annassign").is_some_and(|annotated| {
        let words: Vec<String> = leaves(annotated).into_iter().skip(1).map(text).take_while(|word| word != "=").collect();
        annotation_name(&words.concat()).rsplit('.').next() == Some("ClassVar")
    })
}

fn is_default(visit: &Visit<'_>) -> bool {
    let own = leaves(visit.node).first().map(|name| text(name)).unwrap_or_default();
    visit.ancestors.iter().any(|a| a.kind == "classdef")
        && !visit.ancestors.iter().any(|a| a.kind == "funcdef")
        && !CONFIGURATION.contains(&own.as_str())
        && !is_class_var(visit.node)
        && MUTABLE.iter().any(|shape| shape.matches(visit.node))
}

/// Reports the shared defaults of a class body that no model library copies.
pub struct MutableClassDefaultCheck {
    message: String,
}

impl MutableClassDefaultCheck {
    /// A check with the message of the rule.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

impl ProjectCheck for MutableClassDefaultCheck {
    fn project(&self, trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        let classes = Classes::of(trees);
        trees
            .iter()
            .flat_map(|(path, tree)| {
                let module = module_name(path).unwrap_or_default();
                let imports = import_aliases(tree, Some(path));
                of_kinds(tree, &["expr_stmt"])
                    .into_iter()
                    .filter(is_default)
                    .filter(|visit| {
                        let owner = visit.ancestors.iter().rev().find(|a| SCOPES.contains(&a.kind.as_str()));
                        !owner.is_some_and(|class| derives_from_model(class, tree, &imports, &module, &classes))
                    })
                    .map(|visit| ProjectMatch { path: path.clone(), span: Some(visit.node.span), message: self.message.clone() })
                    .collect::<Vec<_>>()
            })
            .collect()
    }
}
