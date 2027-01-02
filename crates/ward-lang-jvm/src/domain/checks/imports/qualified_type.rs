//! A type written with its package when its simple name resolves to the same type (imported, in
//! `java.lang`, or in the file's own package), and a member read through the name of an
//! enclosing type, such as `Req.MAX` inside `Req`.
use crate::domain::checks::imports::import_declarations::{declarations, package_of};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{RuleCheck, Visit, text, visits};
use ward_analysis_engine::domain::rule::RuleMatch;
use ward_analysis_api::domain::ir::SourceUnit;
use std::collections::BTreeSet;

const JAVA_LANG: &str = "java.lang";
const JAVA_LANG_SUPERTYPES: [&str; 17] = [
    "Object",
    "Exception",
    "RuntimeException",
    "Error",
    "Throwable",
    "Thread",
    "Enum",
    "Record",
    "Runnable",
    "Comparable",
    "Iterable",
    "AutoCloseable",
    "CharSequence",
    "Number",
    "IllegalArgumentException",
    "IllegalStateException",
    "UnsupportedOperationException",
];
const BODIES: [&str; 8] = [
    "classBody",
    "recordBody",
    "enumBodyDeclarations",
    "interfaceBody",
    "classBodyDeclaration",
    "interfaceBodyDeclaration",
    "memberDeclaration",
    "interfaceMemberDeclaration",
];
const DECLARING: [&str; 6] = [
    "variableDeclaratorId",
    "methodDeclaration",
    "classDeclaration",
    "recordDeclaration",
    "enumDeclaration",
    "interfaceDeclaration",
];
const TYPES: [&str; 5] = [
    "classDeclaration",
    "recordDeclaration",
    "enumDeclaration",
    "interfaceDeclaration",
    "annotationTypeDeclaration",
];

/// The `unnecessary-qualified-type` check; `{value}` is the qualified name or the access.
pub struct QualifiedTypeCheck {
    message: String,
    member_message: Option<String>,
}

impl QualifiedTypeCheck {
    /// A check with the message of a qualified type and, to report members, theirs.
    #[must_use]
    pub const fn new(message: String, member_message: Option<String>) -> Self {
        Self {
            message,
            member_message,
        }
    }
}

impl RuleCheck for QualifiedTypeCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let own = package_of(root);
        let imported: BTreeSet<String> = declarations(root)
            .into_iter()
            .filter(|d| !d.is_static && !d.star)
            .map(|d| d.name)
            .collect();
        let mut found: Vec<RuleMatch> = visits(root, &|kind| kind == "classType")
            .iter()
            .filter_map(|visit| {
                let name = qualified_name(visit.node)?;
                (unnecessary(&name, &imported, own.as_deref())
                    && !inherits_unknown(&visit.ancestors, &imported))
                    .then(|| RuleMatch::at(visit.node.span, self.message.replace("{value}", &name)))
            })
            .collect();
        if let Some(member) = &self.member_message {
            found.extend(visits(root, &|kind| kind == "expression").iter().filter_map(|visit| {
                let access = qualified_access(visit)?;
                Some(RuleMatch::at(visit.node.span, member.replace("{value}", &access)))
            }));
        }
        found
    }
}

fn child<'a>(node: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    node.children.iter().find(|c| c.kind == kind)
}

fn qualified_name(ty: &SyntaxNode) -> Option<String> {
    let package = child(ty, "packageName")?;
    let simple = child(ty, "typeIdentifier")?;
    Some(format!("{}.{}", text(package), text(simple)))
}

fn unnecessary(qualified: &str, imported: &BTreeSet<String>, own: Option<&str>) -> bool {
    let package = qualified.rsplit_once('.').map_or("", |(package, _)| package);
    imported.contains(qualified) || package == JAVA_LANG || own == Some(package)
}

/// Whether a type around the node extends or implements a type that is not from the JDK: a member
/// type it inherits could shadow the simple name, and that type is declared in another file.
fn inherits_unknown(ancestors: &[&SyntaxNode], imported: &BTreeSet<String>) -> bool {
    ancestors
        .iter()
        .filter(|node| TYPES.contains(&node.kind.as_str()))
        .flat_map(|declaration| supertypes(declaration))
        .any(|supertype| !from_jdk(&supertype, imported))
}

fn supertypes(declaration: &SyntaxNode) -> Vec<String> {
    let mut found = Vec::new();
    let mut listing = false;
    for part in &declaration.children {
        match part.kind.as_str() {
            "'extends'" | "'implements'" => listing = true,
            "typeType" if listing => found.push(text(part)),
            "typeList" if listing => {
                found.extend(part.children.iter().filter(|c| c.kind == "typeType").map(text));
            }
            _ => listing = false,
        }
    }
    found
}

fn from_jdk(supertype: &str, imported: &BTreeSet<String>) -> bool {
    let name = supertype.split('<').next().unwrap_or_default();
    let jdk = |qualified: &str| qualified.starts_with("java.") || qualified.starts_with("javax.");
    if name.contains('.') {
        return jdk(name);
    }
    JAVA_LANG_SUPERTYPES.contains(&name)
        || imported.iter().any(|i| jdk(i) && i.rsplit('.').next() == Some(name))
}

fn identifier_text(node: &SyntaxNode) -> Option<String> {
    child(node, "identifier").map(text)
}

fn simple_name(expression: &SyntaxNode) -> Option<String> {
    let [primary] = expression.children.as_slice() else {
        return None;
    };
    let [name] = primary.children.as_slice() else {
        return None;
    };
    (expression.kind == "expression" && primary.kind == "primary" && name.kind == "identifier")
        .then(|| text(name))
}

fn member_name(node: &SyntaxNode) -> Option<String> {
    match node.kind.as_str() {
        "identifier" => Some(text(node)),
        "methodCall" => identifier_text(node),
        _ => None,
    }
}

fn qualified_access(visit: &Visit) -> Option<String> {
    let [qualifier, dot, member] = visit.node.children.as_slice() else {
        return None;
    };
    if text(dot) != "." {
        return None;
    }
    let (qualifier, member) = (simple_name(qualifier)?, member_name(member)?);
    (!shadowed(&visit.ancestors, &qualifier, &member)).then(|| text(visit.node))
}

/// Whether the qualifier is needed: no enclosing type has that name, or something between the
/// access and that type declares the member's name or the qualifier's name.
fn shadowed(ancestors: &[&SyntaxNode], qualifier: &str, member: &str) -> bool {
    let owner = ancestors.iter().rposition(|node| {
        TYPES.contains(&node.kind.as_str()) && identifier_text(node).as_deref() == Some(qualifier)
    });
    let Some(owner) = owner else {
        return true;
    };
    ancestors[owner + 1..]
        .iter()
        .filter(|inner| !BODIES.contains(&inner.kind.as_str()))
        .any(|inner| declares(inner, qualifier) || declares(inner, member))
}

fn declares(scope: &SyntaxNode, name: &str) -> bool {
    crate::domain::checks::finder_checks::all_descendants(scope).into_iter().any(|node| {
        DECLARING.contains(&node.kind.as_str()) && identifier_text(node).as_deref() == Some(name)
    })
}
