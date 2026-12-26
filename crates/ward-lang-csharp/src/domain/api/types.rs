//! The type declarations of one file, with the nested ones, as [`ApiType`]s. A generic type is
//! named like its metadata, `Name`n`; a nested type `Outer.Inner`. The members no declaration
//! writes are added too: the `Invoke` of a delegate, the constants of an enum, the constructors
//! the compiler adds and the properties of a record's parameters.

use super::members::{Draft, Owner, read};
use super::refs::{Modifiers, Refs, Variables, is_varargs, names, void};
use crate::domain::syntax::{child, children, has_token, name, text};
use ward_analysis_api::domain::api::{ApiLocation, ApiMember, ApiMemberKind, ApiType, ApiTypeKind, ApiTypeRef, ApiVisibility};
use ward_analysis_api::domain::ir::SyntaxNode;

const DELEGATE: &str = "delegate_declaration";
const ENUM: &str = "enum_declaration";
const BODY: &str = "type_declaration_body";
const CLASS_BODY: &str = "class_body";
const PRIMARY: &str = "primary_parameters";
const PARAMETERS: &str = "parameter_list";
const PUBLIC: &str = "public";

/// Reads the types of one file into `found`.
pub struct TypeReader<'f> {
    path: String,
    found: &'f mut Vec<ApiType>,
}

impl<'f> TypeReader<'f> {
    pub fn new(path: &str, found: &'f mut Vec<ApiType>) -> Self {
        Self { path: path.to_owned(), found }
    }

    /// Reads `declaration`, a `type_declaration` or a `member_declaration` of a type, and the
    /// types nested in it. `prefix` is the namespace or the enclosing type; `outer` holds the type
    /// variables of the enclosing types. A type that no modifier makes public or private has the
    /// visibility `unmarked`: package for a top-level type, private for a nested one.
    pub fn declare(&mut self, declaration: &SyntaxNode, prefix: &str, outer: &Variables, unmarked: ApiVisibility) {
        let Some(shape) = shape(declaration) else {
            return;
        };
        let mods = Modifiers::of(declaration);
        let own = names(child(shape, "type_parameter_list"));
        let mut variables = outer.clone();
        for variable in &own {
            let key = format!("!{}", variables.len());
            variables.insert(variable.clone(), key);
        }
        let refs = Refs::new(variables.clone());
        let arity = if own.is_empty() { String::new() } else { format!("`{}", own.len()) };
        let dot = if prefix.is_empty() { "" } else { "." };
        let type_name = format!("{prefix}{dot}{}{arity}", name(shape).map(text).unwrap_or_default());
        let visibility = mods.visibility(unmarked);
        let is_interface = shape.kind == "interface_declaration";
        let is_struct = matches!(shape.kind.as_str(), "struct_declaration" | "union_declaration") || shape.kind == "record_declaration" && has_token(shape, "struct");
        let clauses: Vec<&SyntaxNode> = children(shape, "type_parameter_constraints_clause").collect();
        let type_parameters = refs.type_parameters(&own, &clauses);
        let supertypes = supertypes(shape, &refs);
        let owner = Owner { path: self.path.clone(), is_interface, is_struct, refs };
        let members = members(declaration, shape, &mods, &owner);
        let is_static = mods.has("static");
        self.found.push(ApiType {
            name: type_name.clone(),
            kind: kind(shape),
            visibility,
            is_final: is_static || mods.has("sealed") || is_struct || shape.kind == ENUM || shape.kind == DELEGATE,
            is_sealed: false,
            is_abstract: is_static || is_interface || mods.has("abstract"),
            type_parameters,
            supertypes,
            members,
            location: ApiLocation { path: self.path.clone(), line: declaration.span.start_line(), column: declaration.span.start_column() },
        });
        for member in class_members(shape) {
            self.declare(member, &type_name, &variables, ApiVisibility::Private);
        }
    }
}

fn shape(declaration: &SyntaxNode) -> Option<&SyntaxNode> {
    let body = child(declaration, BODY).or_else(|| child(declaration, "member_body").and_then(|b| child(b, BODY)))?;
    body.children.first()
}

fn class_members(shape: &SyntaxNode) -> impl Iterator<Item = &SyntaxNode> {
    child(shape, CLASS_BODY).into_iter().flat_map(|body| children(body, "member_declaration"))
}

fn kind(shape: &SyntaxNode) -> ApiTypeKind {
    match shape.kind.as_str() {
        "interface_declaration" => ApiTypeKind::Interface,
        ENUM => ApiTypeKind::Enum,
        "record_declaration" => ApiTypeKind::Record,
        _ => ApiTypeKind::Class,
    }
}

fn supertypes(shape: &SyntaxNode, refs: &Refs) -> Vec<ApiTypeRef> {
    child(shape, "class_base")
        .into_iter()
        .flat_map(|base| children(base, "base_type"))
        .map(|base| refs.type_of(child(base, "type_name").unwrap_or(base)))
        .collect()
}

fn members(declaration: &SyntaxNode, shape: &SyntaxNode, mods: &Modifiers, owner: &Owner) -> Vec<ApiMember> {
    if shape.kind == DELEGATE {
        return invoke(owner, declaration, shape).into_iter().collect();
    }
    if shape.kind == ENUM {
        return constants(owner, shape);
    }
    let mut found: Vec<ApiMember> = class_members(shape)
        .filter_map(|member| child(member, "member_body").and_then(|b| b.children.first()).map(|body| read(owner, member, body)))
        .flatten()
        .collect();
    let added = synthesized(owner, declaration, shape, mods, &found);
    found.extend(added);
    found
}

fn invoke(owner: &Owner, declaration: &SyntaxNode, shape: &SyntaxNode) -> Option<ApiMember> {
    let returned = child(shape, "return_type")?;
    let parameters = child(shape, PARAMETERS);
    Some(
        Draft::new(ApiMemberKind::Method, "Invoke".to_owned(), Modifiers::word(PUBLIC), owner, declaration)
            .signature(Vec::new(), owner.refs.parameters(parameters), owner.refs.type_of(returned))
            .varargs(is_varargs(parameters))
            .build(),
    )
}

fn constants(owner: &Owner, shape: &SyntaxNode) -> Vec<ApiMember> {
    let own = ApiTypeRef::of(&text(name(shape).unwrap_or(shape)));
    child(shape, "enum_body")
        .into_iter()
        .flat_map(|body| children(body, "enum_member_declaration"))
        .map(|member| {
            Draft::new(ApiMemberKind::Field, name(member).map(text).unwrap_or_default(), Modifiers::word(PUBLIC), owner, member)
                .signature(Vec::new(), Vec::new(), own.clone())
                .constant()
                .build()
        })
        .collect()
}

/// The constructor of the primary parameters, the default constructor and the record properties.
fn synthesized(owner: &Owner, declaration: &SyntaxNode, shape: &SyntaxNode, mods: &Modifiers, declared: &[ApiMember]) -> Vec<ApiMember> {
    let mut added = Vec::new();
    let primary = child(shape, PRIMARY);
    let parameters = primary.and_then(|list| child(list, PARAMETERS));
    if primary.is_some() {
        added.push(constructor(owner, declaration, parameters, Modifiers::word(PUBLIC)));
    }
    if shape.kind == "record_declaration" {
        added.extend(record_properties(owner, declaration, parameters));
    }
    let has_constructor = declared.iter().any(|member| member.kind == ApiMemberKind::Constructor);
    if !owner.is_interface && !mods.has("static") && !has_constructor && (primary.is_none() || owner.is_struct) {
        let access = if mods.has("abstract") { "protected" } else { PUBLIC };
        added.push(constructor(owner, declaration, None, Modifiers::word(access)));
    }
    added
}

fn constructor(owner: &Owner, declaration: &SyntaxNode, parameters: Option<&SyntaxNode>, mods: Modifiers) -> ApiMember {
    Draft::new(ApiMemberKind::Constructor, ApiMember::CONSTRUCTOR.to_owned(), mods, owner, declaration)
        .signature(Vec::new(), owner.refs.parameters(parameters), void())
        .varargs(is_varargs(parameters))
        .build()
}

fn record_properties(owner: &Owner, declaration: &SyntaxNode, parameters: Option<&SyntaxNode>) -> Vec<ApiMember> {
    parameters
        .into_iter()
        .flat_map(|list| children(list, "parameter"))
        .map(|parameter| {
            let property = format!("get_{}", name(parameter).map(text).unwrap_or_default());
            Draft::new(ApiMemberKind::Method, property, Modifiers::word(PUBLIC), owner, declaration)
                .signature(Vec::new(), Vec::new(), owner.refs.type_of(child(parameter, "type_").unwrap_or(parameter)))
                .build()
        })
        .collect()
}
