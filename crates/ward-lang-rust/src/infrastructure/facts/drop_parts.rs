//! Whether the analyzer knows every part that dropping a value walks. It answers "nothing to drop"
//! for a type it does not know, so a field whose type is in a crate that is not loaded, such as the
//! table inside a map of the standard library, would read as a field with nothing to drop.
use ra_ap_hir as hir;
use ra_ap_ide_db::RootDatabase;
use std::collections::HashSet;

/// Whether no part that dropping a value of `ty` walks is of a type the analyzer does not know, or
/// of a kind whose parts it does not give.
pub(super) fn all_known<'db>(db: &'db RootDatabase, ty: &hir::Type<'db>) -> bool {
    known(db, ty, &mut HashSet::new())
}

/// `seen` ends the walk of a recursive type.
fn known<'db>(db: &'db RootDatabase, ty: &hir::Type<'db>, seen: &mut HashSet<hir::Type<'db>>) -> bool {
    if !seen.insert(ty.clone()) {
        return true;
    }
    if ty.is_unknown() {
        return false;
    }
    if holds_nothing_to_drop(db, ty) {
        return true;
    }
    parts(db, ty).is_some_and(|parts| parts.iter().all(|part| known(db, part, seen)))
}

/// Whether dropping a value of `ty` looks at nothing inside it, whatever it holds.
fn holds_nothing_to_drop(db: &RootDatabase, ty: &hir::Type<'_>) -> bool {
    let indirect = ty.is_reference() || ty.is_raw_ptr() || ty.is_fn();
    let primitive = ty.is_never() || ty.as_builtin().is_some();
    // A type the analyzer does not know could pass for `Copy`.
    indirect || primitive || ty.as_adt().is_some_and(|adt| never_dropped(db, adt)) || (!ty.contains_unknown() && ty.is_copy(db))
}

/// A union, `PhantomData` or `ManuallyDrop`.
fn never_dropped(db: &RootDatabase, adt: hir::Adt) -> bool {
    match adt {
        hir::Adt::Union(_) => true,
        hir::Adt::Struct(declared) => {
            super::expression_types::is_library(db, declared.module(db).krate(db)) && matches!(declared.name(db).as_str(), "PhantomData" | "ManuallyDrop")
        }
        hir::Adt::Enum(_) => false,
    }
}

/// The types of what a value of `ty` owns, or none when its kind does not give them: a trait
/// object, a projection that is not normalized, an array of a length that is not known.
fn parts<'db>(db: &'db RootDatabase, ty: &hir::Type<'db>) -> Option<Vec<hir::Type<'db>>> {
    if ty.is_tuple() {
        return Some(ty.tuple_fields(db));
    }
    if let Some(element) = ty.as_slice() {
        return Some(vec![element]);
    }
    if let Some((element, _)) = ty.as_array(db) {
        return Some(vec![element]);
    }
    if let Some(closure) = ty.as_closure() {
        return Some(closure.captured_items(db).iter().map(|capture| capture.captured_ty(db)).collect());
    }
    match ty.as_adt_with_args()? {
        (hir::Adt::Enum(declared), arguments) => Some(variant_fields(db, declared, arguments.into_iter().flatten().collect())),
        _ => Some(ty.fields(db).into_iter().map(|(_, field)| field).collect()),
    }
}

/// The types of the fields of every variant, with the type arguments of the enum put in.
fn variant_fields<'db>(db: &'db RootDatabase, declared: hir::Enum, arguments: Vec<hir::Type<'db>>) -> Vec<hir::Type<'db>> {
    let fields = declared.variants(db).into_iter().flat_map(|variant| variant.fields(db));
    fields.map(|field| field.ty(db).instantiate(db, &arguments)).collect()
}
