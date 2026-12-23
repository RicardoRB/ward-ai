//! Converts the typer's types and members into the references and targets rules read.
use super::jtype::{Bindings, JType, OBJECT};
use super::model::{ABSTRACT, FINAL, JvmClass, JvmField, JvmMethod, Kind, PRIVATE, PROTECTED, PUBLIC, TypeParam, NEVER_RETURNS};
use ward_analysis_api::domain::types::{Accessibility, CallTarget, FieldRef, TypeKind, TypeRef, TypeShape};

const CONTINUATION: &str = "kotlin.coroutines.Continuation";

/// The display name of a class: nested classes are separated by dots.
pub(super) fn display(binary: &str) -> String {
    binary.replace('$', ".")
}

pub(super) fn display_all(names: &[String]) -> Vec<String> {
    names.iter().map(|name| display(name)).collect()
}

fn plain(name: &str) -> TypeRef {
    TypeRef { name: display(name), arguments: Vec::new(), array_depth: 0, primitive: false }
}

/// The reference to a class by name, no arguments.
pub(super) fn class_ref(name: &str) -> TypeRef {
    plain(name)
}

/// The reference to `ty`; none for the null type and for wildcards.
pub(super) fn reference(ty: &JType, bounds: &Bindings) -> Option<TypeRef> {
    match ty {
        JType::Primitive(name) => Some(TypeRef { name: name.clone(), arguments: Vec::new(), array_depth: 0, primitive: true }),
        JType::Class { .. } if ty.is_null() => None,
        JType::Class { name, args } => {
            let arguments: Option<Vec<TypeRef>> = args.iter().map(|arg| reference(arg, bounds)).collect();
            Some(TypeRef { name: display(name), arguments: arguments.unwrap_or_default(), array_depth: 0, primitive: false })
        }
        JType::Array(component) => reference(component, bounds).map(deeper),
        JType::Var(name) => reference(&bounds.get(name).cloned().unwrap_or_else(JType::object), &Bindings::new()),
        JType::Wildcard { .. } => None,
    }
}

fn deeper(base: TypeRef) -> TypeRef {
    TypeRef { array_depth: base.array_depth + 1, ..base }
}

/// The reference to the erasure of `ty`: no type arguments.
pub(super) fn erased(ty: &JType, bounds: &Bindings) -> Option<TypeRef> {
    match ty {
        JType::Class { name, .. } => Some(plain(name)),
        JType::Array(component) => erased(component, bounds).map(deeper),
        other => reference(other, bounds),
    }
}

fn first_bound(params: &[TypeParam]) -> impl Iterator<Item = (String, JType)> + '_ {
    params.iter().map(|p| (p.name.clone(), p.bounds.first().cloned().unwrap_or_else(JType::object)))
}

/// The target of a call to `method` declared by `owner`.
pub(super) fn target(owner: &JvmClass, method: &JvmMethod) -> Option<CallTarget> {
    let bounds: Bindings = first_bound(&owner.type_params).chain(first_bound(&method.type_params)).collect();
    let mut params: Option<Vec<TypeRef>> = method.params.iter().map(|param| erased(param, &bounds)).collect();
    if let Some(list) = params.as_mut().filter(|_| method.is_suspend()) {
        list.push(plain(CONTINUATION));
    }
    let overloads = overloads(owner, method, &bounds, params.as_deref()?);
    Some(CallTarget {
        overloads,
        declaring_type: Some(plain(&owner.name)),
        name: method.name.clone(),
        parameters: params?,
        return_type: reference(&method.returns, &bounds),
        is_static: method.is_static(),
        is_varargs: method.is_varargs(),
        never_returns: method.access & NEVER_RETURNS != 0,
        annotations: display_all(&method.annotations),
        parameter_annotations: method.param_annotations.iter().map(|each| display_all(each)).collect(),
        declaring_annotations: display_all(&owner.annotations),
        compatible_with: method.compatible_with.clone(),
        type_parameters: method.type_params.iter().map(|p| p.name.clone()).collect(),
        declaring_type_parameters: owner.type_params.iter().map(|p| p.name.clone()).collect(),
        is_final: Some(method.access & FINAL != 0),
        annotation_values: method.annotation_values.clone(),
        declaring_annotation_values: owner.annotation_values.clone(),
        is_abstract: Some(method.access & ABSTRACT != 0),
        accessibility: Some(accessibility(method.access)),
        parameter_names: method.param_names.clone(),
        ..CallTarget::default()
    })
}

/// The parameter lists of the other methods of `owner` with the name and the arity of `method`.
fn overloads(owner: &JvmClass, method: &JvmMethod, bounds: &Bindings, own: &[TypeRef]) -> Vec<Vec<TypeRef>> {
    owner
        .methods
        .iter()
        .filter(|other| other.name == method.name && other.params.len() == method.params.len())
        .filter_map(|other| other.params.iter().map(|param| erased(param, bounds)).collect::<Option<Vec<_>>>())
        .filter(|params| params != own)
        .collect()
}

pub(super) fn field_ref(field: &JvmField) -> FieldRef {
    FieldRef {
        name: field.name.clone(),
        ty: erased(&field.ty, &Bindings::new()),
        is_static: field.access & super::model::STATIC != 0,
        is_final: field.access & FINAL != 0,
        annotations: display_all(&field.annotations),
        accessibility: None,
    }
}

/// Who can see a member with these access flags; a member with none of the three modifiers is
/// package-private, which is `Internal` here.
fn accessibility(access: u16) -> Accessibility {
    if access & PUBLIC != 0 {
        Accessibility::Public
    } else if access & PROTECTED != 0 {
        Accessibility::Protected
    } else if access & PRIVATE != 0 {
        Accessibility::Private
    } else {
        Accessibility::Internal
    }
}

/// What kind of declaration a class is.
pub(super) fn kind_of(class: &JvmClass) -> TypeKind {
    match class.kind {
        Kind::Interface => TypeKind::Interface,
        Kind::Enum => TypeKind::Enum,
        Kind::Record => TypeKind::Record,
        Kind::Annotation => TypeKind::Annotation,
        Kind::Class => TypeKind::Class,
    }
}

/// The shape of a declared class.
pub(super) fn shape(class: &JvmClass) -> TypeShape {
    let bounds: Bindings = first_bound(&class.type_params).collect();
    let mut supertypes = Vec::new();
    if class.superclass.is_none() && class.name != OBJECT {
        supertypes.push(TypeRef { name: OBJECT.to_owned(), arguments: Vec::new(), array_depth: 0, primitive: false });
    }
    supertypes.extend(class.supertypes().into_iter().filter_map(|supertype| reference(supertype, &bounds)));
    TypeShape {
        kind: kind_of(class),
        is_abstract: class.is_abstract(),
        is_final: class.is_final(),
        is_sealed: class.sealed,
        supertypes,
    }
}

/// Whether a member of `owner` with these access flags is inherited by `subtype`.
pub(super) fn visible(access: u16, owner: &JvmClass, subtype: &JvmClass) -> bool {
    if access & PRIVATE != 0 || access & 0x1000 != 0 {
        return false;
    }
    let package_private = access & (PUBLIC | PROTECTED) == 0;
    !package_private || owner.package() == subtype.package()
}
