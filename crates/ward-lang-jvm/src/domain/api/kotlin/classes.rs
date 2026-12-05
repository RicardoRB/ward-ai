//! The classes, interfaces and objects of a Kotlin file as API types, with the constructors and the
//! members the compiler generates: `componentN` and `copy` of a data class and the entries of an
//! enum.

use super::super::jtype::source;
use super::super::syntax::{child, children, find, has_token, text};
use super::members::{Members, location, parameter, parameters_of};
use super::types::{Modifiers, Refs, declare, named_class, type_parameter_names, unit};
use ward_analysis_api::domain::api::{
    ApiMember, ApiMemberKind, ApiParameter, ApiType, ApiTypeKind, ApiTypeRef, ApiVisibility,
};
use ward_analysis_api::domain::ir::SyntaxNode;

const CLASS: &str = "classDeclaration";
const COMPANION: &str = "companionObject";
const PRIMARY: &str = "primaryConstructor";
const NAME: &str = "simpleIdentifier";

/// Whether `node` declares a class, interface or object.
pub(super) fn is_type(node: &SyntaxNode) -> bool {
    matches!(node.kind.as_str(), CLASS | "objectDeclaration" | COMPANION)
}

/// The simple name of a class, interface or object declaration.
pub(super) fn name_of(node: &SyntaxNode) -> String {
    child(node, NAME).map_or_else(
        || if node.kind == COMPANION { "Companion".to_owned() } else { String::new() },
        text,
    )
}

/// The declarations in the body of a class, object or enum, in source order.
pub(super) fn declarations(type_: &SyntaxNode) -> Vec<&SyntaxNode> {
    children(type_, "classBody")
        .into_iter()
        .chain(children(type_, "enumClassBody"))
        .flat_map(|body| children(body, "classMemberDeclaration"))
        .filter_map(|member| member.children.first())
        .collect()
}

/// Reads the types of one file.
pub(super) struct TypeReader<'p> {
    pub path: &'p str,
}

impl TypeReader<'_> {
    /// Adds the API type of `node`, then its member types, to `found`; `binary` has `$` before a
    /// member type.
    pub(super) fn read(
        &self,
        node: &SyntaxNode,
        binary: &str,
        outer: &Refs<'_>,
        found: &mut Vec<ApiType>,
    ) {
        let modifiers = Modifiers::of(node);
        let kind = kind(node, &modifiers);
        let scoped = outer.with_scope(outer.scope.in_class(binary, &type_parameter_names(node)));
        let (refs, type_parameters) = declare(node, "C", &scoped);
        let body = declarations(node);
        let sealed = modifiers.has("sealed");
        found.push(ApiType {
            name: source(binary),
            kind,
            visibility: modifiers.visibility(),
            is_final: is_final(kind, &modifiers),
            is_sealed: sealed,
            is_abstract: modifiers.has("abstract") || sealed || kind == ApiTypeKind::Interface,
            type_parameters,
            supertypes: supertypes(node, &refs),
            members: self.members(node, binary, kind, &body, &refs),
            location: location(self.path, node),
        });
        for nested in body.into_iter().filter(|declaration| is_type(declaration)) {
            self.read(nested, &format!("{binary}${}", name_of(nested)), &refs, found);
        }
    }

    fn members(
        &self,
        node: &SyntaxNode,
        binary: &str,
        kind: ApiTypeKind,
        body: &[&SyntaxNode],
        refs: &Refs<'_>,
    ) -> Vec<ApiMember> {
        let reader = Members::new(self.path, refs.clone(), kind == ApiTypeKind::Interface);
        let generated = Constructors {
            path: self.path,
            refs,
        };
        let mut found = Vec::new();
        if kind == ApiTypeKind::Class {
            found.extend(generated.of(node, body));
            for parameter in primary_parameters(node).into_iter().filter(|p| is_property(p)) {
                found.extend(reader.constructor_property(parameter));
            }
            if Modifiers::of(node).has("data") {
                found.extend(generated.data_members(node, binary));
            }
        }
        if kind == ApiTypeKind::Enum {
            found.extend(generated.entries(node, binary));
        }
        for declaration in body {
            found.extend(reader.of(declaration));
        }
        found
    }
}

fn kind(node: &SyntaxNode, modifiers: &Modifiers) -> ApiTypeKind {
    if node.kind != CLASS {
        ApiTypeKind::Object
    } else if has_token(node, "interface") {
        ApiTypeKind::Interface
    } else if modifiers.has("enum") {
        ApiTypeKind::Enum
    } else if modifiers.has("annotation") {
        ApiTypeKind::Annotation
    } else {
        ApiTypeKind::Class
    }
}

/// A class is closed unless `open`, `abstract` or `sealed`.
fn is_final(kind: ApiTypeKind, modifiers: &Modifiers) -> bool {
    match kind {
        ApiTypeKind::Interface => false,
        ApiTypeKind::Class => {
            !(modifiers.has("open") || modifiers.has("abstract") || modifiers.has("sealed"))
        }
        _ => true,
    }
}

fn supertypes(node: &SyntaxNode, refs: &Refs<'_>) -> Vec<ApiTypeRef> {
    child(node, "delegationSpecifiers")
        .map_or_else(Vec::new, |list| children(list, "delegationSpecifier"))
        .into_iter()
        .filter_map(|specifier| find(specifier, "userType"))
        .map(|written| refs.of(written))
        .filter(|type_ref| type_ref.erasure != "java.lang.Object")
        .collect()
}

/// The parameters of the primary constructor of `node`.
fn primary_parameters(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    child(node, PRIMARY)
        .and_then(|primary| child(primary, "classParameters"))
        .map_or_else(Vec::new, |list| children(list, "classParameter"))
}

/// Whether a constructor parameter declares a property.
fn is_property(parameter: &SyntaxNode) -> bool {
    has_token(parameter, "val") || has_token(parameter, "var")
}

struct Constructors<'p, 'r, 'a> {
    path: &'p str,
    refs: &'r Refs<'a>,
}

impl Constructors<'_, '_, '_> {
    /// The primary constructor, the secondary ones, or the implicit one when the class writes none.
    fn of(&self, node: &SyntaxNode, body: &[&SyntaxNode]) -> Vec<ApiMember> {
        let primary = child(node, PRIMARY);
        let secondaries: Vec<&SyntaxNode> = body
            .iter()
            .copied()
            .filter(|declaration| declaration.kind == "secondaryConstructor")
            .collect();
        let mut found = Vec::new();
        if primary.is_some() || secondaries.is_empty() {
            let visibility =
                primary.map_or(ApiVisibility::Public, |found| Modifiers::of(found).visibility());
            found.push(self.constructor(
                primary.unwrap_or(node),
                visibility,
                self.primary_parameters(node),
            ));
        }
        for secondary in secondaries {
            found.push(self.constructor(
                secondary,
                Modifiers::of(secondary).visibility(),
                parameters_of(secondary, self.refs),
            ));
        }
        found
    }

    fn primary_parameters(&self, node: &SyntaxNode) -> Vec<ApiParameter> {
        primary_parameters(node)
            .into_iter()
            .map(|written| parameter(written, self.refs))
            .collect()
    }

    fn constructor(
        &self,
        at: &SyntaxNode,
        visibility: ApiVisibility,
        parameters: Vec<ApiParameter>,
    ) -> ApiMember {
        ApiMember {
            kind: ApiMemberKind::Constructor,
            name: ApiMember::CONSTRUCTOR.to_owned(),
            visibility,
            is_static: false,
            is_final: false,
            is_abstract: false,
            is_default: false,
            is_varargs: false,
            type_parameters: Vec::new(),
            parameters,
            type_ref: unit(),
            location: location(self.path, at),
        }
    }

    /// The `componentN` functions and the `copy` function of a data class.
    fn data_members(&self, node: &SyntaxNode, binary: &str) -> Vec<ApiMember> {
        let copied: Vec<ApiParameter> = self
            .primary_parameters(node)
            .into_iter()
            .map(|found| ApiParameter {
                type_ref: found.type_ref,
                has_default: true,
            })
            .collect();
        let mut found: Vec<ApiMember> = copied
            .iter()
            .enumerate()
            .map(|(index, copy)| {
                let name = format!("component{}", index + 1);
                self.generated(name, Vec::new(), copy.type_ref.clone(), node)
            })
            .collect();
        found.push(self.generated("copy".to_owned(), copied, named_class(binary), node));
        found
    }

    fn generated(
        &self,
        name: String,
        parameters: Vec<ApiParameter>,
        type_ref: ApiTypeRef,
        at: &SyntaxNode,
    ) -> ApiMember {
        ApiMember {
            kind: ApiMemberKind::Method,
            name,
            visibility: ApiVisibility::Public,
            is_static: false,
            is_final: true,
            is_abstract: false,
            is_default: false,
            is_varargs: false,
            type_parameters: Vec::new(),
            parameters,
            type_ref,
            location: location(self.path, at),
        }
    }

    /// The entries of an enum class as constants of the enum.
    fn entries(&self, node: &SyntaxNode, binary: &str) -> Vec<ApiMember> {
        children(node, "enumClassBody")
            .into_iter()
            .flat_map(|body| children(body, "enumEntries"))
            .flat_map(|list| children(list, "enumEntry"))
            .map(|entry| ApiMember {
                kind: ApiMemberKind::Field,
                name: child(entry, NAME).map(text).unwrap_or_default(),
                visibility: ApiVisibility::Public,
                is_static: true,
                is_final: true,
                is_abstract: false,
                is_default: false,
                is_varargs: false,
                type_parameters: Vec::new(),
                parameters: Vec::new(),
                type_ref: named_class(binary),
                location: location(self.path, entry),
            })
            .collect()
    }
}
