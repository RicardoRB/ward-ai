//! Each declaration of the given kinds that a declaration test accepts from its type facts.
use crate::domain::checks::finder_checks::{TypedFind, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FactKind, SpanFacts, TypeKind, TypeRef};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const CLASSES: [&str; 3] = ["classDeclaration", "enumDeclaration", "recordDeclaration"];
const CLASS_ONLY: [&str; 1] = ["classDeclaration"];
const CLASS_FACTS: [FactKind; 2] = [FactKind::Shape, FactKind::Members];
const CONSTRUCTOR: &str = "<init>";
const AUTO_FACTORY: &str = "com.google.auto.factory.AutoFactory";
const INJECT: [&str; 3] = [
    "javax.inject.Inject",
    "jakarta.inject.Inject",
    "com.google.inject.Inject",
];

/// A test on a declaration and the facts at its span.
type Test = fn(&SyntaxNode, &SpanFacts) -> bool;

/// A declaration test with the node kinds it reads and the facts it needs.
pub struct Declared {
    kinds: &'static [&'static str],
    facts: &'static [FactKind],
    test: Test,
}

impl Declared {
    /// The test registered under `name`, if there is one.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        let (kinds, facts, test): (&'static [&'static str], &'static [FactKind], Test) = match name
        {
            "compatible-with-misuse" => (
                &["methodDeclaration"],
                &[FactKind::Call],
                compatible_with_misuse,
            ),
            "comparable-type-mismatch" => (&CLASSES, &CLASS_FACTS, comparable_type_mismatch),
            "annotation-implementation" => (&CLASSES, &CLASS_FACTS, annotation_implementation),
            "auto-factory-injected" => (&CLASS_ONLY, &CLASS_FACTS, auto_factory_injected),
            "auto-value-builder-constructor" => {
                (&CLASS_ONLY, &CLASS_FACTS, auto_value_builder_constructor)
            }
            _ => return None,
        };
        Some(Self { kinds, facts, test })
    }

    /// What the test reads.
    #[must_use]
    pub fn need(&self) -> FactNeed {
        FactNeed::of(self.kinds, self.facts)
    }

    /// The finder reporting each declaration the test accepts.
    pub fn finder(self) -> TypedFind {
        Box::new(move |root, types| {
            visits(root, &|kind| self.kinds.contains(&kind))
                .into_iter()
                .filter(|visit| (self.test)(visit.node, types.at(&visit.node.span)))
                .map(|visit| visit.node.span)
                .collect()
        })
    }
}

/// A method with a parameter annotated `@CompatibleWith` whose value names no type parameter of
/// the method or of its class.
fn compatible_with_misuse(_: &SyntaxNode, facts: &SpanFacts) -> bool {
    facts.call.as_ref().is_some_and(|method| {
        method.compatible_with.iter().any(|value| {
            !value.is_empty()
                && !method.type_parameters.contains(value)
                && !method.declaring_type_parameters.contains(value)
        })
    })
}

/// A non-generic class implementing `Comparable<T>` where `T` is neither the class nor one of its
/// supertypes.
fn comparable_type_mismatch(declaration: &SyntaxNode, facts: &SpanFacts) -> bool {
    let own = declaration.children.iter().find(|c| c.kind == "identifier");
    let generic = declaration
        .children
        .iter()
        .any(|c| c.kind == "typeParameters");
    let (Some(shape), Some(members), Some(own)) = (&facts.shape, &facts.members, own) else {
        return false;
    };
    if generic {
        return false;
    }
    let own = text(own);
    let related = |argument: &TypeRef| {
        let simple = argument.name.rsplit('.').next().unwrap_or(&argument.name);
        simple == own || members.ancestors.iter().any(|a| a.name == argument.name)
    };
    shape
        .supertypes
        .iter()
        .filter(|ty| ty.name == "java.lang.Comparable" && ty.arguments.len() == 1)
        .map(|ty| &ty.arguments[0])
        .filter(|argument| argument.array_depth == 0)
        .any(|argument| !related(argument))
}

/// A class implementing `java.lang.annotation.Annotation` by hand without declaring both
/// `equals(Object)` and `hashCode()`.
fn annotation_implementation(_: &SyntaxNode, facts: &SpanFacts) -> bool {
    let (Some(shape), Some(members)) = (&facts.shape, &facts.members) else {
        return false;
    };
    if matches!(shape.kind, TypeKind::Annotation | TypeKind::Interface) {
        return false;
    }
    let declares = |name: &str, arity: usize| {
        members
            .methods
            .iter()
            .any(|m| m.name == name && m.parameters.len() == arity)
    };
    let annotation = members
        .ancestors
        .iter()
        .any(|t| t.name == "java.lang.annotation.Annotation");
    annotation && !(declares("equals", 1) && declares("hashCode", 0))
}

/// A class annotated `@AutoFactory` with a constructor annotated `@Inject`, or a constructor with
/// both annotations.
fn auto_factory_injected(_: &SyntaxNode, facts: &SpanFacts) -> bool {
    let Some(members) = &facts.members else {
        return false;
    };
    let on_class = members.annotations.iter().any(|a| a == AUTO_FACTORY);
    members
        .methods
        .iter()
        .filter(|m| m.name == CONSTRUCTOR)
        .filter(|c| c.annotations.iter().any(|a| INJECT.contains(&a.as_str())))
        .any(|c| on_class || c.annotations.iter().any(|a| a == AUTO_FACTORY))
}

/// A class annotated `@AutoValue.Builder` with a constructor that runs statements.
fn auto_value_builder_constructor(declaration: &SyntaxNode, facts: &SpanFacts) -> bool {
    facts.members.as_ref().is_some_and(|m| {
        m.annotations
            .iter()
            .any(|a| a == "com.google.auto.value.AutoValue.Builder")
    }) && all_descendants(declaration)
        .into_iter()
        .filter(|n| n.kind == "constructorDeclaration")
        .any(|constructor| {
            constructor
                .children
                .iter()
                .filter(|c| c.kind == "block")
                .any(|block| block.children.iter().any(|p| p.kind == "blockStatement"))
        })
}
