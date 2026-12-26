//! How the analyzer's types are spelled as Ward's type facts (#1276): the path of an item from its
//! crate, and the `TypeRef` of a type.
use ra_ap_hir as hir;
use ra_ap_ide_db::RootDatabase;
use std::ops::ControlFlow;
use ward_analysis_api::domain::types::TypeRef;

/// The path of an item of `module`, from its crate: `regex::re::Regex`; the names of the standard
/// library are given bare, as a Rust file writes them.
pub(super) fn path_of(db: &RootDatabase, module: hir::Module, name: &hir::Name) -> String {
    let krate = module.krate(db);
    let mut parts: Vec<String> = Vec::new();
    if !is_library(db, krate) {
        parts.extend(krate.display_name(db).map(|crate_name| crate_name.to_string().replace('-', "_")));
        parts.extend(module.path_to_root(db).into_iter().rev().filter_map(|step| step.name(db)).map(|step| step.as_str().to_owned()));
    }
    parts.push(name.as_str().to_owned());
    parts.join("::")
}

fn is_global_allocator(db: &RootDatabase, ty: &hir::Type<'_>) -> bool {
    ty.as_adt().is_some_and(|adt| adt.name(db).as_str() == "Global" && is_library(db, adt.module(db).krate(db)))
}

pub(super) fn is_library(db: &RootDatabase, krate: hir::Crate) -> bool {
    krate.display_name(db).is_some_and(|name| matches!(name.to_string().as_str(), "core" | "alloc" | "std"))
}

/// The type as Ward spells a type fact: references are `&` and `&mut`, an array `[;N]`, a slice
/// `[]`, a tuple `(,)`, the unit `()`, a raw pointer `*const` or `*mut`, each with what it holds as
/// its argument; a type of the standard library is its bare name and any other the path of its
/// crate. None for a type the analyzer knows only in part.
pub(super) fn type_ref(db: &RootDatabase, ty: &hir::Type<'_>) -> Option<TypeRef> {
    if ty.contains_unknown() {
        return None;
    }
    let cases: [Case; 3] = [pointer, sequence, named];
    for case in cases {
        if let ControlFlow::Break(spelled) = case(db, ty) {
            return spelled;
        }
    }
    wrapping(db, "_", &[])
}

/// A case of `type_ref`: it breaks with the spelling of the types it settles, and goes on for the others.
type Case = for<'a> fn(&RootDatabase, &hir::Type<'a>) -> ControlFlow<Option<TypeRef>>;

/// A type `name` that holds `held` as its arguments.
fn wrapping(db: &RootDatabase, name: &str, held: &[&hir::Type<'_>]) -> Option<TypeRef> {
    let arguments = held.iter().map(|inner| type_ref(db, inner)).collect::<Option<Vec<_>>>()?;
    Some(TypeRef { name: name.to_owned(), arguments, array_depth: 0, primitive: false })
}

/// A reference or a raw pointer.
fn pointer(db: &RootDatabase, ty: &hir::Type<'_>) -> ControlFlow<Option<TypeRef>> {
    if let Some((inner, mutability)) = ty.as_reference() {
        return ControlFlow::Break(wrapping(db, if mutability == hir::Mutability::Mut { "&mut" } else { "&" }, &[&inner]));
    }
    let Some((inner, mutability)) = ty.as_raw_ptr() else { return ControlFlow::Continue(()) };
    ControlFlow::Break(wrapping(db, if mutability == hir::Mutability::Mut { "*mut" } else { "*const" }, &[&inner]))
}

/// An array, a slice, the unit or a tuple.
fn sequence(db: &RootDatabase, ty: &hir::Type<'_>) -> ControlFlow<Option<TypeRef>> {
    if let Some((element, length)) = ty.as_array(db) {
        return ControlFlow::Break(wrapping(db, &format!("[;{length}]"), &[&element]));
    }
    if let Some(element) = ty.as_slice() {
        return ControlFlow::Break(wrapping(db, "[]", &[&element]));
    }
    if ty.is_unit() {
        return ControlFlow::Break(wrapping(db, "()", &[]));
    }
    let fields = ty.tuple_fields(db);
    if fields.is_empty() {
        return ControlFlow::Continue(());
    }
    ControlFlow::Break(wrapping(db, "(,)", &fields.iter().collect::<Vec<_>>()))
}

/// A built-in, a struct, enum or union, a trait object or a type parameter.
fn named(db: &RootDatabase, ty: &hir::Type<'_>) -> ControlFlow<Option<TypeRef>> {
    if let Some(builtin) = ty.as_builtin() {
        return ControlFlow::Break(Some(TypeRef { name: builtin.name().as_str().to_owned(), arguments: Vec::new(), array_depth: 0, primitive: true }));
    }
    if let Some(adt) = ty.as_adt() {
        return ControlFlow::Break(declared(db, ty, adt));
    }
    if let Some(dynamic) = ty.as_dyn_trait() {
        return ControlFlow::Break(wrapping(db, &format!("dyn {}", dynamic.name(db).as_str()), &[]));
    }
    let Some(parameter) = ty.as_type_param(db) else { return ControlFlow::Continue(()) };
    ControlFlow::Break(wrapping(db, parameter.name(db).as_str(), &[]))
}

fn declared(db: &RootDatabase, ty: &hir::Type<'_>, adt: hir::Adt) -> Option<TypeRef> {
    // The allocator of a collection is the global one unless the code says otherwise, and is left out.
    let arguments = ty.type_arguments().filter(|argument| !is_global_allocator(db, argument)).map(|argument| type_ref(db, &argument)).collect::<Option<Vec<_>>>()?;
    Some(TypeRef { name: path_of(db, adt.module(db), &adt.name(db)), arguments, array_depth: 0, primitive: false })
}
