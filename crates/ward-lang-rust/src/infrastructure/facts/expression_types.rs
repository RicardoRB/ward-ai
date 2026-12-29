//! What the types of an expression, a pattern or an item decide, for the lints of #1280: the sizes
//! and alignments a cast changes, the discriminants of an enum a cast truncates, whether an
//! iterator's items are `Copy`, whether a dropped value has anything to drop, the variants a `_`
//! arm stands for and the provided methods an `impl` leaves out. Each answer is a note on the span
//! of the place the lint reports, and a note is left out whenever the analyzer does not know every
//! type it rests on, so the checks that read it stay silent.
use ra_ap_hir::{self as hir, AsAssocItem, HasAttrs, HasSource, ModuleDef, PathResolution, Semantics};
use ra_ap_ide_db::{RootDatabase, famous_defs::FamousDefs};
use crate::domain::fact_lints::{DROPPING_STRUCT, PLAIN_STRUCT};
use super::drop_parts;
use ra_ap_syntax::{AstNode, TextRange, ast, ast::HasArgList as _, ast::HasAttrs as _, ast::HasVisibility as _};
use ward_analysis_api::domain::types::SpanFacts;

/// A fact for a range of the file: the range is the one Ward's tree gives the place.
pub(super) struct Placed {
    pub range: TextRange,
    pub facts: SpanFacts,
}

fn note(facts: &mut Vec<String>, text: String) {
    facts.push(text);
}

pub(super) fn is_library(db: &RootDatabase, krate: hir::Crate) -> bool {
    krate.display_name(db).is_some_and(|name| matches!(name.to_string().as_str(), "core" | "alloc" | "std"))
}

fn library_function(db: &RootDatabase, function: hir::Function) -> bool {
    is_library(db, function.module(db).krate(db))
}

/// The notes of an expression: of a cast, of a few methods of the standard library and of the calls
/// of `drop` and `forget`.
pub(super) fn notes<'db>(sema: &Semantics<'db, RootDatabase>, db: &'db RootDatabase, expr: &ast::Expr) -> Vec<String> {
    let mut found = Vec::new();
    match expr {
        ast::Expr::CastExpr(cast) => cast_notes(sema, db, cast, expr, &mut found),
        ast::Expr::MethodCallExpr(call) => method_notes(sema, db, call, &mut found),
        ast::Expr::CallExpr(call) => {
            dropped_notes(sema, db, call, &mut found);
            struct_note(sema, db, expr, constructed(sema, call), &mut found);
        }
        ast::Expr::RecordExpr(_) => struct_note(sema, db, expr, true, &mut found),
        ast::Expr::RefExpr(borrow) if auto_deref_argument(sema, db, borrow) => note(&mut found, "auto_deref_argument".to_owned()),
        _ => {}
    }
    found
}

/// Whether `call` builds a tuple struct by its name, which a function that returns one does not.
fn constructed(sema: &Semantics<'_, RootDatabase>, call: &ast::CallExpr) -> bool {
    let Some(ast::Expr::PathExpr(callee)) = call.expr() else { return false };
    let resolved = callee.path().and_then(|path| sema.resolve_path(&path));
    matches!(resolved, Some(PathResolution::Def(ModuleDef::Adt(hir::Adt::Struct(_))) | PathResolution::SelfType(_)))
}

/// Notes on the expression that builds a struct whether the struct has a `Drop`.
fn struct_note(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, expr: &ast::Expr, builds: bool, found: &mut Vec<String>) {
    if !builds {
        return;
    }
    let Some(ty) = sema.type_of_expr(expr).map(|info| info.original) else { return };
    let Some(hir::Adt::Struct(_)) = ty.as_adt() else { return };
    let Some(scope) = sema.scope(expr.syntax()) else { return };
    let Some(dropping) = FamousDefs(sema, scope.module().krate(db)).core_ops_Drop() else { return };
    let kind = if ty.impls_trait(db, dropping, &[]) { DROPPING_STRUCT } else { PLAIN_STRUCT };
    note(found, kind.to_owned());
}

/// How many bits the discriminants of a fieldless enum need, at most.
fn enum_bits(db: &RootDatabase, declared: hir::Enum) -> Option<u32> {
    if declared.is_data_carrying(db) {
        return None;
    }
    let mut widest = 0;
    for variant in declared.variants(db) {
        let value = variant.eval(db).ok()?;
        let bits = if value >= 0 { 128 - (value as u128).leading_zeros() } else { 128 - (!value as u128).leading_zeros() + 1 };
        widest = widest.max(bits);
    }
    Some(widest)
}

/// The size and alignment of a type whose layout the analyzer settles.
fn layout_of(db: &RootDatabase, ty: &hir::Type<'_>) -> Option<(u64, u64)> {
    if ty.contains_unknown() {
        return None;
    }
    ty.layout(db).ok().map(|layout| (layout.size(), layout.align()))
}

fn is_c_void(db: &RootDatabase, ty: &hir::Type<'_>) -> bool {
    ty.as_adt().is_some_and(|adt| adt.name(db).as_str() == "c_void")
}

fn cast_notes(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, cast: &ast::CastExpr, whole: &ast::Expr, found: &mut Vec<String>) {
    let Some(operand) = cast.expr() else { return };
    let (Some(from), Some(to)) = (sema.type_of_expr(&operand), sema.type_of_expr(whole)) else { return };
    let (from, to) = (from.original, to.original);
    if let Some(hir::Adt::Enum(declared)) = from.as_adt() && let Some(bits) = enum_bits(db, declared) {
        note(found, format!("enum_cast_bits:{bits}"));
    }
    pointer_alignment(db, &from, &to, found);
    slice_sizes(db, &from, &to, found);
}

/// `*const A as *const B`: the alignments of `A` and `B`.
pub(super) fn pointer_alignment(db: &RootDatabase, from: &hir::Type<'_>, to: &hir::Type<'_>, found: &mut Vec<String>) {
    let (Some((from, _)), Some((to, _))) = (from.as_raw_ptr(), to.as_raw_ptr()) else { return };
    if is_c_void(db, &from) || is_c_void(db, &to) {
        return;
    }
    if let (Some((_, from_align)), Some((_, to_align))) = (layout_of(db, &from), layout_of(db, &to)) {
        note(found, format!("ptr_cast_align:{from_align}:{to_align}"));
    }
}

/// `*const [A]` or `&[A]` cast to `*const [B]`: the sizes of `A` and `B`.
fn slice_sizes(db: &RootDatabase, from: &hir::Type<'_>, to: &hir::Type<'_>, found: &mut Vec<String>) {
    let (Some(from), Some(to)) = (slice_behind(from), to.as_raw_ptr().and_then(|(inner, _)| inner.as_slice())) else { return };
    if let (Some((from_size, _)), Some((to_size, _))) = (layout_of(db, &from), layout_of(db, &to)) {
        note(found, format!("slice_cast_size:{from_size}:{to_size}"));
    }
}

/// The element type of the slice a raw pointer or a reference points to.
fn slice_behind<'db>(ty: &hir::Type<'db>) -> Option<hir::Type<'db>> {
    let inner = ty.as_raw_ptr().map(|(inner, _)| inner).or_else(|| ty.as_reference().map(|(inner, _)| inner))?;
    inner.as_slice()
}

fn method_notes(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, call: &ast::MethodCallExpr, found: &mut Vec<String>) {
    let Some(name) = call.name_ref() else { return };
    let method = name.text().to_string();
    let watched = matches!(method.as_str(), "cloned" | "flat_map" | "to_owned" | "to_vec" | "to_path_buf" | "to_os_string" | "to_string");
    if !watched {
        return;
    }
    let Some(function) = sema.resolve_method_call(call).filter(|function| library_function(db, *function)) else { return };
    note(found, "std_method".to_owned());
    match method.as_str() {
        "cloned" => cloned_copy(sema, db, call, found),
        "flat_map" => flat_map_option(sema, db, call, function, found),
        _ => {}
    }
}

/// `.cloned()` on an iterator of `&T` or an `Option<&T>` or `Option<&mut T>`, where `T` is `Copy`.
fn cloned_copy(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, call: &ast::MethodCallExpr, found: &mut Vec<String>) {
    let Some(receiver) = call.receiver().and_then(|receiver| sema.type_of_expr(&receiver)) else { return };
    let receiver = receiver.original;
    let iterator = receiver.clone().impls_iterator(db);
    let held = if iterator { receiver.clone().iterator_item(db) } else { option_content(db, &receiver) };
    // `Option<&mut T>` has `cloned` and `copied` as `Option<&T>` has; an iterator of `&mut T` has neither.
    let Some((inner, mutability)) = held.as_ref().and_then(hir::Type::as_reference) else { return };
    if (mutability == hir::Mutability::Shared || !iterator) && !inner.contains_unknown() && inner.is_copy(db) {
        note(found, "cloned_copy".to_owned());
    }
}

/// The type an `Option` holds.
fn option_content<'db>(db: &'db RootDatabase, ty: &hir::Type<'db>) -> Option<hir::Type<'db>> {
    let adt = ty.as_adt()?;
    (adt.name(db).as_str() == "Option" && is_library(db, adt.module(db).krate(db))).then(|| ty.type_arguments().next())?
}

/// `.flat_map(f)` on an iterator, where `f` returns an `Option`.
fn flat_map_option(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, call: &ast::MethodCallExpr, function: hir::Function, found: &mut Vec<String>) {
    let on_iterator = matches!(function.as_assoc_item(db).map(|item| item.container(db)), Some(hir::AssocItemContainer::Trait(owner)) if owner.name(db).as_str() == "Iterator");
    let Some(argument) = call.arg_list().and_then(|list| list.args().next()) else { return };
    let returned = sema.type_of_expr(&argument).and_then(|info| info.original.as_callable(db)).map(|callable| callable.return_type(db));
    let option = returned.is_some_and(|ty| !ty.contains_unknown() && option_content(db, &ty).is_some());
    if on_iterator && option {
        note(found, "flat_map_option".to_owned());
    }
}

/// `drop(value)` or `forget(value)` of a value with nothing to drop.
fn dropped_notes(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, call: &ast::CallExpr, found: &mut Vec<String>) {
    let Some(ast::Expr::PathExpr(callee)) = call.expr() else { return };
    let Some(path) = callee.path() else { return };
    let Some(called) = path.segment().and_then(|segment| segment.name_ref()).map(|name| name.text().to_string()) else { return };
    if called != "drop" && called != "forget" {
        return;
    }
    let Some(PathResolution::Def(ModuleDef::Function(function))) = sema.resolve_path(&path) else { return };
    let in_mem = library_function(db, function) && function.module(db).name(db).is_some_and(|name| name.as_str() == "mem");
    let Some(argument) = call.arg_list().and_then(|list| list.args().next()) else { return };
    let Some(info) = sema.type_of_expr(&argument) else { return };
    let ty = info.original;
    let plain = !ty.contains_unknown() && !ty.is_unit() && ty.as_reference().is_none() && !ty.is_copy(db);
    if in_mem && plain && ty.drop_glue(db) == hir::DropGlue::None && drop_parts::all_known(db, &ty) {
        note(found, format!("dropped_non_drop:{called}"));
    }
}

/// Whether a type names a type parameter, written or implied by `impl Trait`.
pub(super) fn names_parameter(db: &RootDatabase, ty: &hir::Type<'_>) -> bool {
    let mut found = false;
    ty.walk(db, |part| found |= part.as_type_param(db).is_some() || part.as_impl_traits(db).is_some());
    found
}

/// The type a `&*value` is given to: the type a `let` writes, or the parameter of the function it
/// is an argument of, as the function is declared.
fn expected_reference<'db>(sema: &Semantics<'db, RootDatabase>, db: &'db RootDatabase, borrow: &ast::RefExpr) -> Option<hir::Type<'db>> {
    if let Some(statement) = borrow.syntax().parent().and_then(ast::LetStmt::cast) {
        return sema.resolve_type(&statement.ty()?);
    }
    let list = borrow.syntax().parent().and_then(ast::ArgList::cast)?;
    let position = list.args().position(|argument| argument.syntax() == borrow.syntax())?;
    let call = list.syntax().parent()?;
    let params = match ast::MethodCallExpr::cast(call.clone()) {
        Some(method) => declaration(db, sema.resolve_method_call(&method)?).params_without_self(db),
        None => declaration(db, called_by_path(sema, &ast::CallExpr::cast(call)?)?).assoc_fn_params(db),
    };
    params.get(position).map(|param| param.ty().clone())
}

/// The function a call by path reaches. `Trait::f(&mut *x)` leaves the type of `x` to the argument:
/// nothing converts it, and the analyzer resolves the path to the one impl the argument picks, so
/// that impl's parameter would look concrete.
fn called_by_path(sema: &Semantics<'_, RootDatabase>, call: &ast::CallExpr) -> Option<hir::Function> {
    let Some(ast::Expr::PathExpr(callee)) = call.expr() else { return None };
    let path = callee.path()?;
    let through_trait = path.qualifier().is_some_and(|qualifier| matches!(sema.resolve_path(&qualifier), Some(PathResolution::Def(ModuleDef::Trait(_)))));
    match sema.resolve_path(&path).filter(|_| !through_trait) {
        Some(PathResolution::Def(ModuleDef::Function(function))) => Some(function),
        _ => None,
    }
}

/// The function whose parameters say what a call of `function` takes: for a method of a trait or of
/// an implementation of one, the method the trait declares. `From<&str>` for a type names `&str` in
/// its implementation, while the trait takes a type parameter that the argument itself decides.
fn declaration(db: &RootDatabase, function: hir::Function) -> hir::Function {
    let Some(owner) = function.as_assoc_item(db).and_then(|item| item.container_or_implemented_trait(db)) else { return function };
    let name = function.name(db);
    let declared = owner.items(db).into_iter().find_map(|item| match item {
        hir::AssocItem::Function(candidate) if candidate.name(db) == name => Some(candidate),
        _ => None,
    });
    declared.unwrap_or(function)
}

/// `&*value` or `&mut *value` given where a function takes a reference of exactly that type, or to
/// a `let` that writes it, and `value` is a smart pointer or a collection, not a reference:
/// `&value` would be converted to it. A trait object is not such a type: `&value` of a `Box<dyn T>`
/// given where `&dyn T` is expected asks for the box itself to implement `T`.
fn auto_deref_argument<'db>(sema: &Semantics<'db, RootDatabase>, db: &'db RootDatabase, borrow: &ast::RefExpr) -> bool {
    let Some(ast::Expr::PrefixExpr(deref)) = borrow.expr() else { return false };
    let (Some(ast::UnaryOp::Deref), Some(inner)) = (deref.op_kind(), deref.expr()) else { return false };
    let Some(param) = expected_reference(sema, db, borrow) else { return false };
    let (Some(written), Some(held)) = (sema.type_of_expr(&ast::Expr::RefExpr(borrow.clone())), sema.type_of_expr(&inner)) else { return false };
    let held = held.original;
    let names_no_trait_object = param.as_reference().is_some_and(|(referent, _)| referent.as_dyn_trait().is_none());
    let concrete = names_no_trait_object && !param.contains_unknown() && !names_parameter(db, &param);
    concrete && written.original == param && held.as_adt().is_some() && !held.contains_unknown()
}

/// What a `_` pattern shows: whether it matches a value of the unit type, and the one variant it
/// stands for in a `match`.
pub(super) struct Wildcard {
    pub unit: bool,
    pub single_variant: Option<String>,
}

pub(super) fn wildcard(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, pattern: &ast::WildcardPat) -> Wildcard {
    let single_variant = single_variant(sema, db, pattern).map(|name| format!("single_variant:{name}"));
    let unit = ignored_here(pattern) && sema.type_of_pat(&ast::Pat::WildcardPat(pattern.clone())).is_some_and(|info| info.original.is_unit());
    Wildcard { unit, single_variant }
}

/// Whether a `_` in this place is one the lint is about: not a parameter of a function, and not
/// the pattern of a `let` that writes no type.
fn ignored_here(pattern: &ast::WildcardPat) -> bool {
    let Some(parent) = pattern.syntax().parent() else { return true };
    if let Some(parameter) = ast::Param::cast(parent.clone()) {
        return parameter.syntax().ancestors().nth(1).is_none_or(|owner| ast::ParamList::cast(owner.clone()).is_none_or(|list| list.syntax().parent().is_none_or(|item| ast::Fn::cast(item).is_none())));
    }
    ast::LetStmt::cast(parent).is_none_or(|statement| statement.ty().is_some())
}

/// The variants a pattern names, when each is matched whole; none when the pattern names anything
/// else or only part of a variant.
fn variants_covered(sema: &Semantics<'_, RootDatabase>, pattern: &ast::Pat, into: &mut Vec<hir::EnumVariant>) -> Option<()> {
    let named = |path: Option<ast::Path>| match sema.resolve_path(&path?)? {
        PathResolution::Def(ModuleDef::EnumVariant(variant)) => Some(variant),
        _ => None,
    };
    match pattern {
        ast::Pat::OrPat(alternatives) => alternatives.pats().try_for_each(|alternative| variants_covered(sema, &alternative, into)),
        ast::Pat::ParenPat(inner) => variants_covered(sema, &inner.pat()?, into),
        ast::Pat::RefPat(inner) => variants_covered(sema, &inner.pat()?, into),
        ast::Pat::PathPat(path) => {
            into.push(named(path.path())?);
            Some(())
        }
        ast::Pat::TupleStructPat(tuple) => {
            tuple.fields().all(|field| irrefutable(sema, &field)).then_some(())?;
            into.push(named(tuple.path())?);
            Some(())
        }
        ast::Pat::RecordPat(record) => {
            let fields = record.record_pat_field_list()?;
            fields.fields().all(|field| field.pat().is_none_or(|inner| irrefutable(sema, &inner))).then_some(())?;
            into.push(named(record.path())?);
            Some(())
        }
        _ => None,
    }
}

/// A pattern that matches every value: `_`, `..` or a plain binding.
fn irrefutable(sema: &Semantics<'_, RootDatabase>, pattern: &ast::Pat) -> bool {
    match pattern {
        ast::Pat::WildcardPat(_) | ast::Pat::RestPat(_) => true,
        ast::Pat::IdentPat(binding) => binding.pat().is_none() && sema.resolve_bind_pat_to_const(binding).is_none(),
        _ => false,
    }
}

/// The name of the one variant a last `_` arm of a `match` on an enum stands for.
fn single_variant(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, pattern: &ast::WildcardPat) -> Option<String> {
    let arm = pattern.syntax().parent().and_then(ast::MatchArm::cast)?;
    let list = arm.syntax().parent().and_then(ast::MatchArmList::cast)?;
    let matched = list.syntax().parent().and_then(ast::MatchExpr::cast)?;
    let arms: Vec<ast::MatchArm> = list.arms().collect();
    if arms.last()? != &arm || arms.len() < 2 || arms.iter().any(|each| each.guard().is_some()) {
        return None;
    }
    let ty = sema.type_of_expr(&matched.expr()?)?.original.strip_references();
    let hir::Adt::Enum(declared) = ty.as_adt()? else { return None };
    let std_enum = is_library(db, declared.module(db).krate(db)) && matches!(declared.name(db).as_str(), "Option" | "Result");
    let open = declared.attrs(db).is_non_exhaustive() && declared.module(db).krate(db) != sema.scope(matched.syntax())?.module().krate(db);
    if std_enum || open || ty.contains_unknown() {
        return None;
    }
    let mut covered = Vec::new();
    for earlier in &arms[..arms.len() - 1] {
        variants_covered(sema, &earlier.pat()?, &mut covered)?;
    }
    if covered.iter().any(|variant| variant.parent_enum(db) != declared) {
        return None;
    }
    let mut left = declared.variants(db).into_iter().filter(|variant| !covered.contains(variant));
    let only = left.next()?;
    left.next().is_none().then(|| only.name(db).as_str().to_owned())
}

/// The facts of the items an enum or a function declares: the sizes of an enum's variants and the
/// size of the `Copy` types a private function takes by value.
pub(super) fn item(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, node: &ra_ap_syntax::SyntaxNode, binary: bool) -> Vec<Placed> {
    if let Some(declared) = ast::Enum::cast(node.clone()) {
        return variant_sizes(sema, db, &declared).into_iter().collect();
    }
    if let Some(function) = ast::Fn::cast(node.clone()) {
        return by_value_sizes(sema, db, &function, binary);
    }
    Vec::new()
}

/// The two largest variant sizes of an enum, on the span `enum Name { .. }` without its attributes
/// and visibility, as Ward's tree gives it.
fn variant_sizes(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, declared: &ast::Enum) -> Option<Placed> {
    let def = sema.to_def(declared)?;
    let mut sizes = Vec::new();
    for variant in def.variants(db) {
        sizes.push(variant.layout(db).ok()?.size());
    }
    sizes.sort_unstable_by(|left, right| right.cmp(left));
    let (largest, second) = (*sizes.first()?, *sizes.get(1)?);
    let start = declared.enum_token()?.text_range().start();
    let end = declared.variant_list()?.syntax().text_range().end();
    Some(Placed { range: TextRange::new(start, end), facts: SpanFacts { annotations: vec![format!("enum_variant_sizes:{largest}:{second}")], ..SpanFacts::default() } })
}

/// Whether a function can be changed without breaking another crate: it is private or limited to
/// the crate (or `pub` in a binary crate, which no other crate names), is not part of a trait, and
/// has no fixed symbol.
pub(super) fn changeable(function: &ast::Fn, binary: bool) -> bool {
    let plain_pub = !binary && function.visibility().is_some_and(|visibility| !visibility.syntax().to_string().contains('('));
    let in_trait = function.syntax().ancestors().skip(1).take(2).any(|owner| ast::Trait::cast(owner.clone()).is_some() || ast::Impl::cast(owner).is_some_and(|block| block.trait_().is_some()));
    let fixed_symbol = function.attrs().any(|attribute| attribute.simple_name().is_some_and(|name| matches!(name.as_str(), "no_mangle" | "export_name")));
    !plain_pub && !in_trait && !fixed_symbol && function.abi().is_none()
}

fn by_value_sizes(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, function: &ast::Fn, binary: bool) -> Vec<Placed> {
    let (Some(def), Some(list)) = (sema.to_def(function), function.param_list()) else { return Vec::new() };
    // A `pub fn` that no public path of its crate leads to is as free to change as a private one.
    let open = !changeable(function, binary);
    if open && !changeable(function, true) {
        return Vec::new();
    }
    let mut placed = Vec::new();
    for (parameter, written) in def.params_without_self(db).into_iter().zip(list.params()) {
        let ty = parameter.ty();
        let candidate = ty.as_reference().is_none() && ty.as_builtin().is_none() && !ty.contains_unknown() && ty.is_copy(db);
        if let Some((size, _)) = layout_of(db, ty).filter(|_| candidate) {
            placed.push(Placed { range: written.syntax().text_range(), facts: SpanFacts { annotations: vec![format!("by_value_size:{size}")], ..SpanFacts::default() } });
        }
    }
    if open && (placed.is_empty() || !super::exports::hidden_from_other_crates(db, def)) {
        return Vec::new();
    }
    placed
}

/// `missing_provided_methods` for an `impl Trait for Type` that leaves out a method the trait provides.
pub(super) fn missing_provided(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, implementation: &ast::Impl) -> Vec<String> {
    let Some(def) = sema.to_def(implementation) else { return Vec::new() };
    let Some(owner) = def.trait_(db) else { return Vec::new() };
    let written: Vec<String> = def.items(db).into_iter().filter_map(|item| item.name(db)).map(|name| name.as_str().to_owned()).collect();
    let left_out = owner.items(db).into_iter().filter_map(|item| match item {
        hir::AssocItem::Function(function) if function.has_body(db) && !function.is_unstable(db) && !marked_off(db, function) => Some(function.name(db).as_str().to_owned()),
        _ => None,
    });
    if left_out.into_iter().any(|name| !written.contains(&name)) { vec!["missing_provided_methods".to_owned()] } else { Vec::new() }
}

/// Whether a provided method says it is not for the implementor to write: deprecated or hidden.
fn marked_off(db: &RootDatabase, function: hir::Function) -> bool {
    function.source(db).is_some_and(|source| {
        source.value.attrs().any(|attribute| {
            let text = attribute.syntax().text().to_string();
            attribute.simple_name().is_some_and(|name| name == "deprecated") || text.contains("doc(hidden)")
        })
    })
}
