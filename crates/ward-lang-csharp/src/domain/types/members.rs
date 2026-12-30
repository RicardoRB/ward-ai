//! The shape and the members of a declared type, as the port gives them.

use super::model::{Decl, Library, Member, MemberKind, Part, key};
use super::resolve::{Index, Typed, Where, named};
use std::collections::BTreeSet;
use std::sync::Arc;
use ward_analysis_api::domain::types::{Accessibility, CallTarget, FieldRef, TypeKind, TypeMembers, TypeRef, TypeShape};

fn access(mods: &BTreeSet<String>) -> Accessibility {
    let has = |word: &str| mods.contains(word);
    match () {
        () if has("public") => Accessibility::Public,
        () if has("protected") && has("internal") => Accessibility::ProtectedInternal,
        () if has("private") && has("protected") => Accessibility::PrivateProtected,
        () if has("protected") => Accessibility::Protected,
        () if has("internal") => Accessibility::Internal,
        () => Accessibility::Private,
    }
}

/// The shape of a type, when every base it names is a type the project declares.
pub(super) fn shape(index: &Index, type_key: &str) -> Option<TypeShape> {
    let decl = index.decl(type_key)?;
    if decl.has_unresolved_base() {
        return None;
    }
    let has = |word: &str| decl.mods.contains(word);
    Some(TypeShape {
        kind: decl.kind,
        is_abstract: has("abstract") || decl.kind == TypeKind::Interface,
        is_final: has("sealed") || has("static") || matches!(decl.kind, TypeKind::Struct | TypeKind::Enum | TypeKind::Delegate),
        is_sealed: false,
        supertypes: supertypes(index, decl)?,
    })
}

/// The direct supertypes, resolved where each part declares them.
fn supertypes(index: &Index, decl: &Decl) -> Option<Vec<TypeRef>> {
    let mut found: Vec<TypeRef> = Vec::new();
    for part in &decl.parts {
        let at = Where { levels: &part.levels, outer: &part.outer, own: None, type_params: &part.type_params, method_params: &[] };
        let identity = Index::identity(decl, part, &[]);
        for base in &part.bases {
            let typed = index.resolve_with(base.as_ref()?, &at, &identity)?;
            if !found.contains(&typed.ty) {
                found.push(typed.ty);
            }
        }
    }
    Some(found)
}

/// The members of a type and what it inherits, when every type up its chain is declared in the project.
pub(super) fn members(index: &Index, type_key: &str) -> Option<Arc<TypeMembers>> {
    if index.is_open(type_key) {
        return None;
    }
    let decl = index.decl(type_key)?;
    let own = declared(index, type_key, decl);
    let mut result = TypeMembers {
        methods: own.0.into(),
        // The library table lists only the members the rules need, so the rest are not known.
        unresolved_methods: own.2 + usize::from(decl.library == Library::Partial),
        fields: own.1,
        annotations: decl.parts.iter().flat_map(|part| part.attributes.clone()).collect(),
        ..TypeMembers::default()
    };
    result.base_class = base_class(index, decl);
    let mut inherited = Vec::new();
    for ancestor in index.ancestors(type_key) {
        let base = index.decl(&ancestor)?;
        result.ancestors.push(named(&base.name));
        result.ancestor_kinds.push(base.kind);
        result.unresolved_methods += usize::from(base.library == Library::Partial);
        let (methods, fields, _) = declared(index, &ancestor, base);
        inherited.extend(methods.into_iter().filter(|m| m.name != ".ctor" && m.accessibility != Some(Accessibility::Private)));
        // A member of an interface that writes no modifier is public, not private.
        let interface = base.kind == TypeKind::Interface;
        result.inherited_fields.extend(fields.into_iter().filter(|f| interface || f.accessibility != Some(Accessibility::Private)));
    }
    result.inherited_methods = inherited.into();
    Some(Arc::new(result))
}

/// The direct base class: the class the base list names, else the one the kind of type implies.
fn base_class(index: &Index, decl: &Decl) -> Option<TypeRef> {
    for part in &decl.parts {
        let at = Where { levels: &part.levels, outer: &part.outer, own: None, type_params: &part.type_params, method_params: &[] };
        let identity = Index::identity(decl, part, &[]);
        let bases = part.bases.iter().flatten().filter_map(|base| index.resolve_with(base, &at, &identity));
        let class = bases.into_iter().find(|typed| typed.decl.as_deref().and_then(|k| index.decl(k)).is_some_and(|base| matches!(base.kind, TypeKind::Class | TypeKind::Record)));
        if let Some(class) = class {
            return Some(class.ty);
        }
    }
    let implied = match decl.kind {
        TypeKind::Struct => "System.ValueType",
        TypeKind::Enum => "System.Enum",
        TypeKind::Class | TypeKind::Record if decl.name != "System.Object" => "System.Object",
        _ => return None,
    };
    Some(named(implied))
}

type Declared = (Vec<CallTarget>, Vec<FieldRef>, usize);

fn declared(index: &Index, type_key: &str, decl: &Decl) -> Declared {
    let (mut methods, mut fields, mut unresolved) = (Vec::new(), Vec::new(), 0);
    for part in &decl.parts {
        for member in &part.members {
            match member.kind {
                MemberKind::Method | MemberKind::Constructor => match target(index, type_key, decl, part, member) {
                    Some(call) => methods.push(call),
                    None => unresolved += 1,
                },
                MemberKind::Field | MemberKind::Property => fields.push(FieldRef {
                    name: member.name.clone(),
                    ty: index.member_type(type_key, part, member).map(|typed| typed.ty),
                    is_static: member.mods.contains("static"),
                    is_final: false,
                    annotations: member.attributes.clone(),
                    accessibility: Some(access(&member.mods)),
                }),
            }
        }
    }
    (methods, fields, unresolved)
}

pub(super) fn target(index: &Index, type_key: &str, decl: &Decl, part: &Part, member: &Member) -> Option<CallTarget> {
    let at = Where { levels: &part.levels, outer: &part.outer, own: Some(type_key), type_params: &part.type_params, method_params: &member.type_params };
    let identity = Index::identity(decl, part, &member.type_params);
    let resolve = |written: Option<&super::expr::TypeExpr>| -> Option<Typed> { index.resolve_with(written?, &at, &identity) };
    let parameters = member.params.iter().map(|param| resolve(param.ty.as_ref()).map(|typed| typed.ty)).collect::<Option<Vec<_>>>()?;
    let is_ctor = member.kind == MemberKind::Constructor;
    let return_type = if is_ctor { None } else { Some(resolve(member.ty.as_ref())?.ty) };
    let has = |word: &str| member.mods.contains(word);
    let modifiers: Vec<_> = member.params.iter().map(|param| param.modifier).collect();
    // The table of the library gives the types of its parameters and not their names.
    let names: Vec<String> = member.params.iter().map(|param| param.name.clone()).collect();
    Some(CallTarget {
        declaring_type: Some(named(&decl.name)),
        name: member.name.clone(),
        parameters,
        return_type,
        is_static: has("static"),
        is_varargs: member.params.last().is_some_and(|param| param.modifier == Some(ward_analysis_api::domain::types::ParameterModifier::Params)),
        annotations: member.attributes.clone(),
        declaring_annotations: part.attributes.clone(),
        type_parameters: member.type_params.clone(),
        declaring_type_parameters: part.type_params.clone(),
        is_final: Some(!is_ctor && !has("static") && !has("virtual") && !has("abstract") && !has("override") || has("sealed")),
        is_abstract: Some(has("abstract") || (decl.kind == TypeKind::Interface && member.bodyless)),
        accessibility: Some(access(&member.mods)),
        is_virtual: Some(has("virtual")),
        is_override: Some(has("override")),
        is_sealed: Some(has("sealed")),
        parameter_modifiers: if modifiers.iter().any(Option::is_some) { modifiers } else { Vec::new() },
        parameter_names: if names.iter().any(String::is_empty) { Vec::new() } else { names },
        parameter_annotations: parameter_annotations(&member.params),
        ..CallTarget::default()
    })
}

/// The attributes written on each parameter; empty when no parameter has one.
fn parameter_annotations(params: &[super::model::Param]) -> Vec<Vec<String>> {
    if params.iter().all(|param| param.attributes.is_empty()) { Vec::new() } else { params.iter().map(|param| param.attributes.clone()).collect() }
}

/// The key of a declaration.
pub(super) fn key_of(decl: &Decl) -> String {
    key(&decl.name, decl.arity)
}
