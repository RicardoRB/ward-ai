//! What a name means where it is written: the declaration that the innermost scope around it
//! gives, so that an exception about a variable or a field holds for that one alone.
use crate::domain::checks::jnodes::{imported, kids, resolves};
use crate::domain::checks::finder_checks::all_descendants;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const EXPRESSION: &str = "expression";
const BODIES: [&str; 3] = ["classBody", "interfaceBody", "enumBodyDeclarations"];
const CALLABLES: [&str; 4] = [
    "methodDeclaration",
    "constructorDeclaration",
    "compactConstructorDeclaration",
    "interfaceCommonBodyDeclaration",
];
const TYPES: [&str; 4] = [
    "classDeclaration",
    "interfaceDeclaration",
    "enumDeclaration",
    "recordDeclaration",
];

/// A declared variable or field.
pub struct Declaration<'a> {
    /// The body of the type that declares it as a field, none for a local or a parameter.
    pub body: Option<&'a SyntaxNode>,
    /// The written type, empty when none is written.
    pub ty: String,
    /// The modifiers of a field.
    pub modifiers: Vec<String>,
    /// The initializer.
    pub value: Option<&'a SyntaxNode>,
}

impl Declaration<'_> {
    pub fn has(&self, modifier: &str) -> bool {
        self.modifiers.iter().any(|written| written == modifier)
    }

    /// Whether this is a field of an interface, which is static and final.
    pub fn of_interface(&self) -> bool {
        self.body.is_some_and(|body| body.kind == "interfaceBody")
    }

    fn unknown() -> Self {
        Self {
            body: None,
            ty: String::new(),
            modifiers: Vec::new(),
            value: None,
        }
    }
}

/// The declaration that `name` means at `node`, whose `ancestors` are given root first.
pub fn resolve<'a>(
    ancestors: &[&'a SyntaxNode],
    node: &'a SyntaxNode,
    name: &str,
) -> Option<Declaration<'a>> {
    let mut child = node;
    for &scope in ancestors.iter().rev() {
        if let Some(found) = declared_in(scope, child, name) {
            return Some(found);
        }
        child = scope;
    }
    None
}

/// The declaration that an expression reads or writes: a name, `this.name` or `Type.name` of a
/// type of the file.
pub fn referred<'a>(
    root: &'a SyntaxNode,
    ancestors: &[&'a SyntaxNode],
    expression: &'a SyntaxNode,
) -> Option<Declaration<'a>> {
    match expression.children.as_slice() {
        [primary] if primary.kind == "primary" => {
            let name = primary.child("identifier").map(text)?;
            resolve(ancestors, expression, &name)
        }
        [owner, dot, member] if dot.kind == "'.'" && member.kind == "identifier" => {
            let body = match text(owner).as_str() {
                "this" => *ancestors.iter().rfind(|a| BODIES.contains(&a.kind.as_str()))?,
                named => type_body(root, named)?,
            };
            field_in(body, &text(member))
        }
        _ => None,
    }
}

/// The body of the type named `name` that the file declares.
fn type_body<'a>(root: &'a SyntaxNode, name: &str) -> Option<&'a SyntaxNode> {
    visits(root, &|k| TYPES.contains(&k))
        .into_iter()
        .filter(|v| v.node.child("identifier").is_some_and(|id| text(id) == name))
        .find_map(|v| v.node.children.iter().find(|c| c.kind.ends_with("Body")))
}

fn declared_in<'a>(scope: &'a SyntaxNode, child: &SyntaxNode, name: &str) -> Option<Declaration<'a>> {
    let kind = scope.kind.as_str();
    if BODIES.contains(&kind) {
        return field_in(scope, name);
    }
    if CALLABLES.contains(&kind) {
        return parameter_in(scope, name);
    }
    match kind {
        "block" | "switchBlockStatementGroup" => scope
            .children
            .iter()
            .take_while(|holder| !std::ptr::eq(*holder, child))
            .find_map(|holder| local_in(holder, name)),
        "lambdaExpression" => scope.child("lambdaParameters")
            .filter(|parameters| mentions(parameters, name))
            .map(|parameters| parameter_in(parameters, name).unwrap_or_else(Declaration::unknown)),
        "statement" => scope
            .children
            .iter()
            .filter(|c| matches!(c.kind.as_str(), "forControl" | "resourceSpecification"))
            .find(|header| declares(header, name))
            .map(|header| local_in(header, name).unwrap_or_else(Declaration::unknown)),
        "catchClause" => kids(scope, "identifier")
            .iter()
            .any(|id| text(id) == name)
            .then(Declaration::unknown),
        // the name of an `instanceof` pattern has a scope that the tree does not give
        "methodBody" => pattern_named(scope, name).then(Declaration::unknown),
        "recordDeclaration" => scope.child("recordHeader")
            .filter(|header| mentions(header, name))
            .map(|_| Declaration::unknown()),
        _ => None,
    }
}

fn mentions(node: &SyntaxNode, name: &str) -> bool {
    all_descendants(node)
        .iter()
        .any(|n| n.kind == "identifier" && text(n) == name)
}

fn declares(node: &SyntaxNode, name: &str) -> bool {
    all_descendants(node).iter().any(|n| {
        matches!(n.kind.as_str(), "variableDeclaratorId" | "enhancedForControl" | "resource" | "localVariableDeclaration")
            && (text(n) == name || kids(n, "identifier").iter().any(|id| text(id) == name))
    })
}

fn pattern_named(body: &SyntaxNode, name: &str) -> bool {
    all_descendants(body).iter().any(|n| {
        matches!(n.children.as_slice(), [_, word, _, bound, ..]
            if text(word) == "instanceof" && bound.kind == "identifier" && text(bound) == name)
    })
}

fn local_in<'a>(holder: &'a SyntaxNode, name: &str) -> Option<Declaration<'a>> {
    let declaration = if holder.kind == "localVariableDeclaration" {
        holder
    } else {
        holder.child("localVariableDeclaration").or_else(|| {
            all_descendants(holder)
                .into_iter()
                .find(|n| n.kind == "localVariableDeclaration" && holder.kind != "blockStatement")
        })?
    };
    // `var x = value`
    if kids(declaration, "identifier").iter().any(|id| text(id) == name) {
        return Some(Declaration::unknown());
    }
    declarator(declaration, "variableDeclarator", name).map(|one| Declaration {
        body: None,
        ty: declaration.child("typeType").map(text).unwrap_or_default(),
        modifiers: Vec::new(),
        value: one.child("variableInitializer"),
    })
}

/// The declarator of `name`, when the declaration has one of that name.
fn declarator<'a>(declaration: &'a SyntaxNode, kind: &str, name: &str) -> Option<&'a SyntaxNode> {
    let list = declaration.child("variableDeclarators").unwrap_or(declaration);
    kids(list, kind).into_iter().find(|one| one.children.first().is_some_and(|id| text(id) == name))
}

fn parameter_in<'a>(owner: &'a SyntaxNode, name: &str) -> Option<Declaration<'a>> {
    all_descendants(owner.child("formalParameters").unwrap_or(owner))
        .into_iter()
        .filter(|n| matches!(n.kind.as_str(), "formalParameter" | "lastFormalParameter"))
        .find(|p| p.child("variableDeclaratorId").is_some_and(|id| text(id) == name))
        .map(|p| Declaration {
            body: None,
            ty: p.child("typeType").map(text).unwrap_or_default(),
            modifiers: Vec::new(),
            value: None,
        })
}

fn field_in<'a>(body: &'a SyntaxNode, name: &str) -> Option<Declaration<'a>> {
    body.children.iter().find_map(|member| {
        let holder = member.child("memberDeclaration")
            .or_else(|| member.child("interfaceMemberDeclaration"))?;
        let (declaration, kind) = holder.child("fieldDeclaration")
            .map(|d| (d, "variableDeclarator"))
            .or_else(|| holder.child("constDeclaration").map(|d| (d, "constantDeclarator")))?;
        declarator(declaration, kind, name).map(|one| Declaration {
            body: Some(body),
            ty: declaration.child("typeType").map(text).unwrap_or_default(),
            modifiers: member
                .children
                .iter()
                .filter(|c| c.kind.ends_with("modifier") || c.kind.ends_with("Modifier"))
                .map(text)
                .collect(),
            value: one.child("variableInitializer"),
        })
    })
}

/// Whether an assignment, `++` or `--` in a method of the type that declares the field writes it.
pub fn assigned(root: &SyntaxNode, field: &Declaration<'_>, name: &str) -> bool {
    let Some(body) = field.body else {
        return false;
    };
    visits(root, &|k| k == EXPRESSION).into_iter().any(|visit| {
        let Some(target) = written(visit.node) else {
            return false;
        };
        let simple = text(target);
        let simple = simple.rsplit('.').next().unwrap_or_default();
        simple == name
            && visit.ancestors.iter().any(|a| a.kind == "methodDeclaration")
            && referred(root, &visit.ancestors, target)
                .is_some_and(|found| found.body.is_some_and(|own| std::ptr::eq(own, body)))
    })
}

fn written(expression: &SyntaxNode) -> Option<&SyntaxNode> {
    const ASSIGN: [&str; 12] = ["=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<=", ">>=", ">>>="];
    const STEPS: [&str; 2] = ["++", "--"];
    match expression.children.as_slice() {
        [left, operator, _] if ASSIGN.contains(&text(operator).as_str()) => Some(left),
        [one, two] if STEPS.contains(&text(one).as_str()) => Some(two),
        [one, two] if STEPS.contains(&text(two).as_str()) => Some(one),
        _ => None,
    }
}

/// Whether `simple`, written without a package, can only be the type `qualified` of a library:
/// the file declares no type of that name and imports it.
pub fn library_type(root: &SyntaxNode, simple: &str, qualified: &str) -> bool {
    resolves(&imported(root), simple, qualified) && !declares_type(root, simple)
}

/// Whether the file declares a type or an annotation named `name`.
pub fn declares_type(root: &SyntaxNode, name: &str) -> bool {
    visits(root, &|k| TYPES.contains(&k) || k == "annotationTypeDeclaration")
        .iter()
        .any(|v| v.node.child("identifier").is_some_and(|id| text(id) == name))
}

/// The annotations by which a check takes a framework or a generator to set, build or use what
/// they mark, by simple name. A project may declare its own annotation of one of these names,
/// which does none of that.
const FRAMEWORK: [(&str, &[&str]); 4] = [
    ("Inject", &["javax.inject.Inject", "jakarta.inject.Inject", "com.google.inject.Inject"]),
    ("Autowired", &["org.springframework.beans.factory.annotation.Autowired"]),
    ("Builder", &["lombok.Builder"]),
    ("SuperBuilder", &["lombok.experimental.SuperBuilder"]),
];

/// Whether `written`, an annotation as text, has the simple name of a framework annotation of
/// [`FRAMEWORK`] and is not that one: neither written in full nor imported as it.
#[must_use]
pub fn foreign_annotation(root: &SyntaxNode, written: &str) -> bool {
    let written = written.trim_start_matches('@').split('(').next().unwrap_or_default();
    let simple = written.rsplit('.').next().unwrap_or_default();
    FRAMEWORK
        .iter()
        .find(|(name, _)| *name == simple)
        .is_some_and(|(_, known)| !imported_annotation(root, written, known))
}

/// Whether `written`, an annotation name, is one of the `known` qualified ones: written so, or
/// written simply where the file imports it, by name or with its package, and does not declare
/// the name itself.
fn imported_annotation(root: &SyntaxNode, written: &str, known: &[&str]) -> bool {
    if written.contains('.') {
        return known.contains(&written);
    }
    if declares_type(root, written) {
        return false;
    }
    let imports = imported(root);
    match imports.iter().find(|import| import.rsplit('.').next() == Some(written)) {
        Some(import) => known.contains(&import.as_str()),
        None => known.iter().any(|name| {
            name.rsplit_once('.')
                .is_some_and(|(package, simple)| simple == written && imports.contains(&format!("{package}.*")))
        }),
    }
}

/// Whether the annotation `note` can be the one of `known` qualified names that has its simple
/// name: written so, or written simply where the file neither declares that name nor imports it
/// from another place.
pub fn library_annotation(root: &SyntaxNode, note: &SyntaxNode, known: &[&str]) -> bool {
    let written = text(note);
    let written = written.trim_start_matches('@');
    let written = written.split('(').next().unwrap_or_default();
    if written.contains('.') {
        return known.contains(&written);
    }
    let imports = imported(root);
    let explicit = imports
        .iter()
        .find(|import| import.rsplit('.').next() == Some(written));
    !declares_type(root, written)
        && explicit.is_none_or(|import| known.contains(&import.as_str()))
}
