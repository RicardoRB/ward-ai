//! A static import that names a nested type, which an ordinary import of the type can replace. The
//! name says nothing: the owner's declaration does, in the file or in the facts of the import.
use crate::domain::checks::file_types::{body_holders, member_type, top_type};
use crate::domain::checks::imports::import_declarations::{self, Import};
use crate::domain::checks::jnodes::{field_names, holder_modifiers, kid, kids, name};
use crate::domain::checks::finder_checks::{TypedFind, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::FactKind;
use ward_analysis_engine::domain::check::text;
use ward_analysis_engine::domain::rule::FactNeed;

/// What `nested-type-static-import` reads: the typer gives a type to a static single import only
/// when it names a nested type and nothing else.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(&["importDeclaration"], &[FactKind::Type])
}

/// A single static import of a nested type whose owner has no static field or method of the name.
pub fn nested_type_static_import() -> TypedFind {
    Box::new(|root, types| {
        import_declarations::declarations(root)
            .into_iter()
            .filter(|import| import.is_static && !import.star)
            .filter(|import| types.type_of(&import.span).is_some() || file_decides(root, import))
            .map(|import| import.span)
            .collect()
    })
}

/// The declaration in the file of the type `dotted` names, its package first.
fn owner_in_file<'a>(root: &'a SyntaxNode, dotted: &str) -> Option<&'a SyntaxNode> {
    let package = import_declarations::package_of(root)?;
    let mut path = dotted.strip_prefix(&package)?.strip_prefix('.')?.split('.');
    let top = top_type(root, path.next()?)?;
    path.try_fold(top, member_type)
}

/// Whether the file declares the owner, which extends nothing, with a nested type of the imported
/// name and no static member of it.
fn file_decides(root: &SyntaxNode, import: &Import) -> bool {
    let wanted = import.name.rsplit('.').next().unwrap_or_default();
    owner_in_file(root, import.parent()).is_some_and(|owner| {
        member_type(owner, wanted).is_some()
            && !inherits(owner)
            && !has_static_member(owner, wanted)
    })
}

/// Whether the declaration names a supertype, whose static members are imported with its own.
fn inherits(declaration: &SyntaxNode) -> bool {
    declaration
        .children
        .iter()
        .any(|c| c.kind == "'extends'" || c.kind == "'implements'")
}

fn has_static_member(owner: &SyntaxNode, wanted: &str) -> bool {
    let implicit = matches!(
        owner.kind.as_str(),
        "interfaceDeclaration" | "annotationTypeDeclaration"
    );
    enum_constants(owner).any(|constant| name(constant) == wanted)
        || body_holders(owner)
            .into_iter()
            .any(|holder| declares_static(holder, wanted, implicit))
}

fn enum_constants(owner: &SyntaxNode) -> impl Iterator<Item = &SyntaxNode> {
    kids(owner, "enumConstants")
        .into_iter()
        .flat_map(|list| list.children.iter().filter(|c| c.kind == "enumConstant"))
}

/// Whether the member declares a static field or method named `wanted`; a field of an interface
/// or an annotation is static without saying so.
fn declares_static(holder: &SyntaxNode, wanted: &str, implicit: bool) -> bool {
    let Some(member) = kid(holder, "memberDeclaration")
        .or_else(|| kid(holder, "interfaceMemberDeclaration"))
        .or_else(|| kid(holder, "annotationTypeElementRest"))
    else {
        return false;
    };
    let written_static = holder_modifiers(holder).iter().any(|m| m == "static");
    member.children.iter().any(|declaration| match declaration.kind.as_str() {
        "fieldDeclaration" => written_static && field_names(declaration).iter().any(|f| f == wanted),
        "constDeclaration" => kids(declaration, "constantDeclarator")
            .iter()
            .any(|declarator| name(declarator) == wanted),
        "annotationMethodOrConstantRest" => implicit && all_descendants(declaration)
            .iter()
            .any(|id| id.kind == "variableDeclaratorId" && text(id) == wanted),
        _ => written_static && method_name(declaration) == wanted,
    })
}

/// The name of the method a member declares, empty for anything else.
fn method_name(declaration: &SyntaxNode) -> String {
    match declaration.kind.as_str() {
        "methodDeclaration" | "interfaceCommonBodyDeclaration" => name(declaration),
        "genericMethodDeclaration" | "interfaceMethodDeclaration" | "genericInterfaceMethodDeclaration" => {
            declaration.children.iter().map(method_name).collect()
        }
        _ => String::new(),
    }
}
