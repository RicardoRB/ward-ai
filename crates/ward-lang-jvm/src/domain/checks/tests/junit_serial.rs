//! Checks on JUnit 3 tests, JUnitParams methods, serial constructors and incompatible modifiers.
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::jnodes::{kid, kids, members_of, modifiers, name};
use crate::domain::checks::members;
use crate::domain::checks::serialization::serializable_fields::simple;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const CLASS: &str = "classDeclaration";
const MODIFIER_KINDS: [&str; 3] = ["modifier", "classOrInterfaceModifier", "variableModifier"];
const HOLDERS: [&str; 3] = [
    "classBodyDeclaration",
    "typeDeclaration",
    "interfaceBodyDeclaration",
];

fn regex(source: &str) -> Builtin {
    Builtin::new(source)
}

fn has(holder: &SyntaxNode, modifier: &str) -> bool {
    holder
        .children
        .iter()
        .filter(|c| c.kind == "modifier" || c.kind == "classOrInterfaceModifier")
        .any(|c| text(c) == modifier)
}

// ---- junit3-test-not-run ----

fn runnable(holder: &SyntaxNode, method: &SyntaxNode) -> bool {
    let returns_void = kid(method, "typeTypeOrVoid").is_some_and(|t| text(t) == "void");
    let no_parameters =
        kid(method, "formalParameters").is_none_or(|p| kid(p, "formalParameter").is_none());
    has(holder, "public") && !has(holder, "static") && returns_void && no_parameters
}

/// A `test…` method of a `TestCase` subclass that JUnit 3 cannot run.
pub fn junit3_test_not_run() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == CLASS) {
            let extends = kid(visit.node, "typeType")
                .map(text)
                .is_some_and(|n| n == "TestCase" || n.ends_with(".TestCase"));
            if !extends {
                continue;
            }
            for member in members_of(visit.node)
                .into_iter()
                .filter(|m| m.node.kind == "methodDeclaration")
            {
                let method = name(member.node);
                if method.starts_with("test") && !runnable(member.holder, member.node) {
                    hits.push(Hit::with(member.node.span, method));
                }
            }
        }
        hits
    })
}

// ---- junit-parameter-method ----

/// A `@Parameters` annotation, with the methods it names.
static PARAMETERS_METHOD: LazyLock<Builtin> =
    LazyLock::new(|| regex("^@(?:\\w+\\.)*Parameters\\(.*?method=\"([^\"]*)\""));

/// A JUnitParams `@Parameters(method = "...")` that names a method the class does not declare.
pub fn junit_parameter_method() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == CLASS) {
            let all = members_of(visit.node);
            let methods: BTreeSet<String> = all
                .iter()
                .filter(|m| m.node.kind == "methodDeclaration")
                .map(|m| name(m.node))
                .collect();
            for member in &all {
                for node in all_descendants(member.holder)
                    .into_iter()
                    .filter(|n| n.kind == "annotation")
                {
                    let written = text(node);
                    // With `source =`, the method is one of that class.
                    if written.contains("source=") {
                        continue;
                    }
                    let Some(found) = PARAMETERS_METHOD.captures(&written) else {
                        continue;
                    };
                    let listed = found.get(1).unwrap_or_default().to_owned();
                    hits.extend(
                        listed
                            .split(',')
                            .map(str::trim)
                            .filter(|n| !n.is_empty() && !methods.contains(*n))
                            .map(|n| Hit::with(node.span, n)),
                    );
                }
            }
        }
        hits
    })
}

// ---- serial-constructor ----

pub fn implemented(class: &SyntaxNode) -> Vec<String> {
    class
        .children
        .windows(2)
        .find(|pair| pair[0].kind == "'implements'")
        .map(|pair| {
            kids(&pair[1], "typeType")
                .into_iter()
                .map(|t| simple(&text(t)))
                .collect()
        })
        .unwrap_or_default()
}

pub fn superclass(class: &SyntaxNode) -> Option<String> {
    class
        .children
        .windows(2)
        .find(|pair| pair[0].kind == "'extends'")
        .map(|pair| simple(&text(&pair[1])))
}

fn constructors(class: &SyntaxNode) -> Vec<&SyntaxNode> {
    let Some(body) = members::body(class) else {
        return Vec::new();
    };
    members::members(body)
        .into_iter()
        .filter(|m| members::declaration_of(m).kind == members::CONSTRUCTOR)
        .collect()
}

fn takes_nothing(declaration: &SyntaxNode) -> bool {
    kid(declaration, "formalParameters").is_none_or(|list| {
        !all_descendants(list)
            .into_iter()
            .any(|n| n.kind == "formalParameter" || n.kind == "receiverParameter")
    })
}

fn lacks_public_constructor(class: &SyntaxNode) -> bool {
    let all = constructors(class);
    implemented(class).iter().any(|n| n == "Externalizable")
        && !all.is_empty()
        && !all
            .iter()
            .any(|m| has(m, "public") && takes_nothing(members::declaration_of(m)))
}

fn lacks_super_constructor(
    class: &SyntaxNode,
    classes: &BTreeMap<String, &SyntaxNode>,
    all: &[&SyntaxNode],
) -> bool {
    if !implemented(class).iter().any(|n| n == "Serializable") {
        return false;
    }
    let Some(parent) = superclass(class).and_then(|n| classes.get(&n).copied()) else {
        return false;
    };
    let parent_name = name(parent);
    if all.iter().filter(|c| name(c) == parent_name).count() > 1 {
        return false;
    }
    let own = constructors(parent);
    superclass(parent).is_none()
        && implemented(parent).is_empty()
        && !own.is_empty()
        && !own
            .iter()
            .any(|m| !has(m, "private") && takes_nothing(members::declaration_of(m)))
}

/// A serializable class that cannot be deserialized for want of a constructor.
pub fn serial_constructor(externalizable: bool) -> FindBoxed {
    Box::new(move |root, _| {
        let all: Vec<&SyntaxNode> = visits(root, &|k| k == CLASS)
            .into_iter()
            .map(|v| v.node)
            .collect();
        let mut classes: BTreeMap<String, &SyntaxNode> = BTreeMap::new();
        for class in &all {
            classes.entry(name(class)).or_insert(class);
        }
        all.iter()
            .filter(|class| {
                if externalizable {
                    lacks_public_constructor(class)
                } else {
                    lacks_super_constructor(class, &classes, &all)
                }
            })
            .map(|class| Hit::with(class.span, name(class)))
            .collect()
    })
}

// ---- incompatible-modifiers ----

/// A constant of `Modifier`.
static MODIFIER_NAME: LazyLock<Builtin> = LazyLock::new(|| regex("Modifier\\.([A-Z_]+)"));

fn forbidden(root: &SyntaxNode) -> BTreeMap<String, BTreeSet<String>> {
    let mut map = BTreeMap::new();
    for visit in visits(root, &|k| k == "annotationTypeDeclaration") {
        let mut found = BTreeSet::new();
        for written in modifiers(&visit)
            .into_iter()
            .filter(|t| t.starts_with("@IncompatibleModifiers"))
        {
            for capture in MODIFIER_NAME.captures_all(&written) {
                found.extend(capture.get(1).map(str::to_lowercase));
            }
        }
        if !found.is_empty() {
            map.insert(name(visit.node), found);
        }
    }
    map
}

pub fn annotation_name(annotation: &SyntaxNode) -> String {
    let written = text(annotation);
    let bare = written.split('(').next().unwrap_or(&written);
    bare.rsplit(['.', '@']).next().unwrap_or(bare).to_owned()
}

fn keywords(holder: &SyntaxNode) -> Vec<String> {
    holder
        .children
        .iter()
        .filter(|c| MODIFIER_KINDS.contains(&c.kind.as_str()))
        .filter(|c| {
            !all_descendants(c)
                .into_iter()
                .any(|n| n.kind == "annotation")
        })
        .map(text)
        .collect()
}

pub fn annotations(holder: &SyntaxNode) -> Vec<&SyntaxNode> {
    holder
        .children
        .iter()
        .filter(|c| MODIFIER_KINDS.contains(&c.kind.as_str()))
        .flat_map(all_descendants)
        .filter(|n| n.kind == "annotation")
        .collect()
}

/// A declaration with an annotation and a modifier that the annotation forbids.
pub fn incompatible_modifiers() -> FindBoxed {
    Box::new(|root, _| {
        let forbidden = forbidden(root);
        let mut hits = Vec::new();
        if forbidden.is_empty() {
            return hits;
        }
        for visit in visits(root, &|k| HOLDERS.contains(&k)) {
            let present = keywords(visit.node);
            for annotation in annotations(visit.node) {
                let label = annotation_name(annotation);
                if let Some(modifiers) = forbidden.get(&label) {
                    hits.extend(
                        modifiers
                            .iter()
                            .filter(|m| present.contains(m))
                            .map(|m| Hit::with_limit(annotation.span, label.clone(), m.clone())),
                    );
                }
            }
        }
        hits
    })
}
