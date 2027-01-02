//! The distinct types a class depends on, by simple name, through the node kinds the rule names:
//! instantiated types for data abstraction coupling, or every referenced type for fan-out
//! complexity. The members of a nested type belong to that type. The class itself, the types it
//! declares inside itself and the type arguments of a generic type do not count.
//!
//! With [`Counting::Declarations`] it counts instead the distinct types of the fields, local
//! variables, parameters, loop variables, resources and return types of the class; a
//! parameterized type counts as written, and primitives and `java.lang` types do not count.
use crate::domain::checks::jnodes::{kid, name};
use crate::domain::checks::jsyntax::TYPE_KINDS;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const TYPE_ARGUMENTS: &str = "typeArguments";
const DECLARING_KINDS: [&str; 5] = [
    "fieldDeclaration",
    "localVariableDeclaration",
    "formalParameter",
    "enhancedForControl",
    "resource",
];
const TYPE_PARTS: [&str; 2] = ["typeType", "classOrInterfaceType"];
const JAVA_LANG: [&str; 47] = [
    "Boolean",
    "Byte",
    "Character",
    "Class",
    "Double",
    "Enum",
    "Exception",
    "Float",
    "Integer",
    "Iterable",
    "Long",
    "Number",
    "Object",
    "Record",
    "Runnable",
    "Short",
    "String",
    "StringBuilder",
    "StringBuffer",
    "Thread",
    "Throwable",
    "Void",
    "var",
    "boolean",
    "byte",
    "char",
    "double",
    "float",
    "int",
    "long",
    "short",
    "void",
    "RuntimeException",
    "IllegalArgumentException",
    "IllegalStateException",
    "UnsupportedOperationException",
    "Comparable",
    "CharSequence",
    "AutoCloseable",
    "Math",
    "System",
    "Error",
    "Override",
    "Deprecated",
    "SuppressWarnings",
    "FunctionalInterface",
    "SafeVarargs",
];

/// How the types of a class are counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Counting {
    /// Every referenced or created type.
    References,
    /// The declared types of fields, variables, parameters, resources and returns.
    Declarations,
}

impl Counting {
    /// The way written in a rule body.
    #[must_use]
    pub fn named(written: &str) -> Option<Self> {
        match written.to_lowercase().as_str() {
            "references" => Some(Self::References),
            "declarations" => Some(Self::Declarations),
            _ => None,
        }
    }
}

/// What a rule counts.
pub struct Coupling {
    /// How the types are counted.
    pub counting: Counting,
    /// The node kinds whose text names a type.
    pub type_kinds: BTreeSet<String>,
    /// The simple names that do not count.
    pub excluded: BTreeSet<String>,
    /// The largest allowed count.
    pub max: usize,
}

/// The finder of the `class-coupling` check; `{value}` is the count.
pub fn class_coupling(coupling: Coupling) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|kind| kind == "classDeclaration")
            .iter()
            .filter_map(|visit| {
                let mut types = BTreeSet::new();
                match coupling.counting {
                    Counting::Declarations => declared(visit.node, &mut types),
                    Counting::References => collect(visit.node, &coupling, &mut types),
                }
                types.remove(&name(visit.node));
                for nested in all_descendants(visit.node)
                    .into_iter()
                    .filter(|n| TYPE_KINDS.contains(&n.kind.as_str()))
                {
                    types.remove(&name(nested));
                }
                (types.len() > coupling.max)
                    .then(|| Hit::with(visit.node.span, types.len().to_string()))
            })
            .collect()
    })
}

fn collect(node: &SyntaxNode, coupling: &Coupling, types: &mut BTreeSet<String>) {
    // An array creator makes no instance of its element type.
    let makes_array = kid(node, "arrayCreatorRest").is_some();
    for child in &node.children {
        if coupling.type_kinds.contains(child.kind.as_str()) && !(makes_array && child.kind == "createdName") {
            add_name(&text(child), &coupling.excluded, types);
        }
        if !TYPE_KINDS.contains(&child.kind.as_str()) && child.kind != TYPE_ARGUMENTS {
            collect(child, coupling, types);
        }
    }
}

/// Collects the declared types of the class, leaving the nested types to themselves.
fn declared(node: &SyntaxNode, types: &mut BTreeSet<String>) {
    for child in &node.children {
        if DECLARING_KINDS.contains(&child.kind.as_str()) {
            if let Some(ty) = child
                .children
                .iter()
                .find(|part| TYPE_PARTS.contains(&part.kind.as_str()))
            {
                add_declared(&text(ty), types);
            }
        } else if let (true, Some(first)) =
            (child.kind == "methodDeclaration", child.children.first())
        {
            add_declared(&text(first), types);
        }
        if !TYPE_KINDS.contains(&child.kind.as_str()) {
            declared(child, types);
        }
    }
}

fn add_declared(written: &str, types: &mut BTreeSet<String>) {
    let bare = written.replace("[]", "");
    let generics = bare.find('<');
    let raw = generics.map_or(bare.as_str(), |at| &bare[..at]);
    let simple = raw.rsplit('.').next().unwrap_or(raw);
    if !simple.is_empty() && !JAVA_LANG.contains(&simple) {
        types.insert(generics.map_or_else(
            || simple.to_owned(),
            |at| format!("{simple}{}", &bare[at..]),
        ));
    }
}

fn add_name(written: &str, excluded: &BTreeSet<String>, types: &mut BTreeSet<String>) {
    let erased = written.find('<').map_or(written, |at| &written[..at]);
    let simple = erased.rsplit('.').next().unwrap_or(erased);
    if !simple.is_empty() && !excluded.contains(simple) {
        types.insert(simple.to_owned());
    }
}
