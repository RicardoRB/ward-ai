//! What the expression lints of #1281 read besides the type of an expression: a conversion the
//! language already gives without failing, a pointer to a zero-sized type, a pattern the compiler
//! dereferences for the code, a `ref` binding of a reference, a large error type and a renamed
//! parameter of a trait method. Each is a note on the place the lint reports, and a note is left
//! out when the analyzer cannot settle what it rests on.
use super::{Reader, body_of, is_library, path_of};
use ra_ap_hir::{self as hir, AsAssocItem, HasSource};
use ra_ap_ide_db::{RootDatabase, famous_defs::FamousDefs};
use ra_ap_syntax::{AstNode, SyntaxNode, ast, ast::{HasArgList, HasName}};
use ward_analysis_api::domain::types::UnitTypeFacts;

/// The pointer methods that step over elements, which a zero-sized element makes a no-op.
const STEPS: [&str; 6] = ["offset", "wrapping_offset", "add", "sub", "wrapping_add", "wrapping_sub"];

/// The size from which the error type of a `Result` is large, as the lint of the same name has it.
const LARGE_ERROR: u64 = 128;

/// The traits whose methods name their parameters as the code that implements them likes.
const FREE_PARAMETER_NAMES: [&str; 3] = ["From", "TryFrom", "FromStr"];

/// The parameters of `params` whose declared type names a type parameter, an `impl Trait` or
/// something the analyzer cannot settle, as `generic-param:<position>` notes: a rule that reads the
/// type of such a parameter reads only a placeholder.
pub(super) fn generic_notes<'db>(db: &'db RootDatabase, params: &[hir::Param<'db>]) -> Vec<String> {
    let open = |ty: &hir::Type<'db>| {
        let mut open = ty.contains_unknown();
        ty.walk(db, |inner| open |= inner.as_type_param(db).is_some() || inner.as_impl_traits(db).is_some());
        open
    };
    params.iter().enumerate().filter(|(_, param)| open(param.ty())).map(|(position, _)| format!("generic-param:{position}")).collect()
}

/// `trait-fn:<trait>` for a function that is a method of a trait or of an implementation of one,
/// which the name of the type it is declared on does not tell.
pub(super) fn trait_note(db: &RootDatabase, function: hir::Function) -> Option<String> {
    let owner = function.as_assoc_item(db)?.container_or_implemented_trait(db)?;
    Some(format!("trait-fn:{}", path_of(db, owner.module(db), &owner.name(db))))
}

impl Reader<'_> {
    /// The notes of an expression that only the expression lints read.
    pub(super) fn lint_notes(&self, expr: &ast::Expr) -> Vec<String> {
        let found = match expr {
            ast::Expr::MethodCallExpr(call) => self.method_notes(call),
            ast::Expr::CallExpr(call) => self.try_from_note(call),
            _ => None,
        };
        found.into_iter().map(str::to_owned).collect()
    }

    fn method_notes(&self, call: &ast::MethodCallExpr) -> Option<&'static str> {
        let name = call.name_ref()?;
        let receiver = call.receiver()?;
        let arguments = call.arg_list()?.args().count();
        let name = name.text().to_string();
        if STEPS.contains(&name.as_str()) && arguments == 1 {
            let pointer = self.sema.type_of_expr(&receiver)?.original;
            return self.zero_sized_pointee(&pointer).then_some("zst-pointee");
        }
        if name == "try_into" && arguments == 0 && self.sema.resolve_method_call(call).is_some_and(|function| self.trait_function(function, "TryInto")) {
            let source = self.sema.type_of_expr(&receiver)?.original;
            let result = self.sema.type_of_expr(&ast::Expr::MethodCallExpr(call.clone()))?.original;
            return self.infallible(call.syntax(), &source, &result).then_some("infallible-conversion");
        }
        None
    }

    /// Adds `note` to the place `node` is spelled at in the file, beside what is held there.
    fn note(&mut self, node: &SyntaxNode, note: String) {
        let Some(original) = self.sema.original_range_opt(node).filter(|original| original.file_id == self.file) else { return };
        let range = original.range;
        let Ok(span) = self.lines.span(usize::from(range.start())..usize::from(range.end())) else { return };
        let key = UnitTypeFacts::key(&span);
        if let Some(body) = body_of(node) {
            self.owners.insert(key.clone(), body);
        }
        self.facts.entry(key).or_default().annotations.push(note);
    }

    fn pattern_notes(&mut self, pattern: &ast::Pat, node: &SyntaxNode) {
        match pattern {
            ast::Pat::IdentPat(binding) => {
                self.ref_binding(binding, node);
                // A name that spells a constant or a unit variant is matched like a path.
                if binding.name().is_some_and(|name| name.text().starts_with(char::is_uppercase)) {
                    self.adjusted(pattern, node);
                }
            }
            ast::Pat::TupleStructPat(_) | ast::Pat::RecordPat(_) | ast::Pat::TuplePat(_) | ast::Pat::SlicePat(_) | ast::Pat::PathPat(_) | ast::Pat::LiteralPat(_) | ast::Pat::RangePat(_) => {
                self.adjusted(pattern, node);
            }
            _ => {}
        }
    }

    /// `pattern:ref` or `pattern:ref-mut` for a pattern the compiler matches through a reference
    /// that the code does not write.
    fn adjusted(&mut self, pattern: &ast::Pat, node: &SyntaxNode) {
        let adjustments = self.sema.pattern_adjustments(pattern);
        let Some((_, mutability)) = adjustments.first().and_then(hir::Type::as_reference) else { return };
        let note = if mutability == hir::Mutability::Mut { "pattern:ref-mut" } else { "pattern:ref" };
        self.note(node, note.to_owned());
    }

    /// A `ref` binding of a value that is a shared reference already.
    fn ref_binding(&mut self, binding: &ast::IdentPat, node: &SyntaxNode) {
        if binding.ref_token().is_none() || binding.mut_token().is_some() {
            return;
        }
        let Some(held) = self.sema.type_of_binding_in_pat(binding) else { return };
        if shared_inner(&held).and_then(|matched| shared_inner(&matched)).is_some() {
            self.note(node, "ref-binding-to-reference".to_owned());
        }
    }
}

/// Conversions and library types.
impl Reader<'_> {
    /// `T::try_from(x)` where `T` has `From` for the type of `x`, and the call form
    /// `TryInto::try_into(x)` of the same conversion.
    fn try_from_note(&self, call: &ast::CallExpr) -> Option<&'static str> {
        let ast::Expr::PathExpr(callee) = call.expr()? else { return None };
        let path = callee.path()?;
        let trait_name = match path.segment()?.name_ref()?.text().to_string().as_str() {
            "try_from" => "TryFrom",
            "try_into" => "TryInto",
            _ => return None,
        };
        let Some(hir::PathResolution::Def(hir::ModuleDef::Function(function))) = self.sema.resolve_path(&path) else { return None };
        let mut arguments = call.arg_list()?.args();
        let (argument, None) = (arguments.next()?, arguments.next()) else { return None };
        if !self.trait_function(function, trait_name) {
            return None;
        }
        let source = self.sema.type_of_expr(&argument)?.original;
        let result = self.sema.type_of_expr(&ast::Expr::CallExpr(call.clone()))?.original;
        self.infallible(call.syntax(), &source, &result).then_some("infallible-conversion")
    }

    /// Whether `function` is a method of the standard library trait `wanted`, or of an implementation of it.
    fn trait_function(&self, function: hir::Function, wanted: &str) -> bool {
        let owner = function.as_assoc_item(self.db).and_then(|item| item.container_or_implemented_trait(self.db));
        owner.is_some_and(|owner| owner.name(self.db).as_str() == wanted && is_library(self.db, owner.module(self.db).krate(self.db)))
    }

    /// Whether `result`, the `Result` of a conversion from `source`, converts without failing
    /// because its target type has `From<source>`; a conversion of a type into itself is left to
    /// the lint of useless conversions. The error type must be `Infallible`, as `From` gives it: an
    /// implementation of `TryFrom` of the target's own has its own error, while the analyzer may
    /// take a `From` of a type it does not know for one of this source.
    fn infallible(&self, at: &SyntaxNode, source: &hir::Type<'_>, result: &hir::Type<'_>) -> bool {
        let mut arguments = result.type_arguments();
        let (Some(target), Some(error)) = (arguments.next(), arguments.next()) else { return false };
        let fails = !self.is_library_adt(result, "Result") || !self.never_fails(&error);
        if fails || target == *source || target.contains_unknown() || source.contains_unknown() {
            return false;
        }
        let Some(krate) = self.sema.scope(at).map(|scope| scope.module().krate(self.db)) else { return false };
        FamousDefs(self.sema, krate).core_convert_From().is_some_and(|from| target.impls_trait(self.db, from, std::slice::from_ref(source)))
    }

    /// Whether `error` has no value: `Infallible`, an alias of `!` in newer standard libraries.
    fn never_fails(&self, error: &hir::Type<'_>) -> bool {
        error.is_never() || self.is_library_adt(error, "Infallible")
    }

    fn is_library_adt(&self, ty: &hir::Type<'_>, wanted: &str) -> bool {
        ty.as_adt().is_some_and(|adt| adt.name(self.db).as_str() == wanted && is_library(self.db, adt.module(self.db).krate(self.db)))
    }

    /// Whether `pointer` is a raw pointer or a `NonNull` to a type of no size.
    fn zero_sized_pointee(&self, pointer: &hir::Type<'_>) -> bool {
        let raw = pointer.as_raw_ptr().map(|(pointee, _)| pointee);
        let non_null = || self.is_library_adt(pointer, "NonNull").then(|| pointer.type_arguments().next()).flatten();
        let pointee = raw.or_else(non_null);
        pointee.is_some_and(|pointee| !pointee.contains_unknown() && pointee.layout(self.db).is_ok_and(|layout| layout.size() == 0))
    }
}

/// Unresolved facts, declarations and function signatures.
impl Reader<'_> {
    /// Notes the body around a type that does not resolve: an unresolved name stands for a type
    /// variable that the analyzer fills in from the way the value is used, so no type read in that
    /// body says what the code means.
    fn taint_unresolved(&mut self, written: &ast::Type, node: &SyntaxNode) {
        let nested = node.ancestors().skip(1).any(|ancestor| ast::Type::can_cast(ancestor.kind()));
        if nested || !matches!(written, ast::Type::PathType(_) | ast::Type::RefType(_) | ast::Type::SliceType(_) | ast::Type::ArrayType(_) | ast::Type::TupleType(_) | ast::Type::PtrType(_)) {
            return;
        }
        if self.sema.resolve_type(written).is_none_or(|ty| ty.contains_unknown()) {
            self.taint_names(written, node);
        }
    }

    /// Removes the types and notes read in the bodies that name a type that does not resolve; the
    /// call targets stay, since a path the analyzer cannot resolve is given as written.
    pub(super) fn drop_tainted(&mut self) {
        for (key, body) in &self.owners {
            if let Some(facts) = self.facts.get_mut(key).filter(|_| self.tainted.contains(body)) {
                facts.ty = None;
                facts.annotations.clear();
            }
        }
    }

    /// Reads a pattern or a function the walk meets; `depth` is 0 outside macro expansions.
    pub(super) fn read_declaration(&mut self, node: &SyntaxNode, depth: usize) {
        if let Some(pattern) = ast::Pat::cast(node.clone()) {
            self.pattern_notes(&pattern, node);
        } else if depth == 0 && let Some(function) = ast::Fn::cast(node.clone()) {
            self.function_notes(&function);
        } else if depth == 0 && let Some(written) = ast::Type::cast(node.clone()) {
            self.taint_unresolved(&written, node);
        }
    }

    fn function_notes(&mut self, function: &ast::Fn) {
        let Some(declared) = self.sema.to_def(function) else { return };
        self.large_error(function, declared);
        self.renamed_parameters(function, declared);
        self.parameter_notes(function, declared);
    }

    /// `large-error:<bytes>` on the return type of a function that returns a `Result` whose error is large.
    fn large_error(&mut self, function: &ast::Fn, declared: hir::Function) {
        let Some(written) = function.ret_type().and_then(|ret| ret.ty()) else { return };
        let returned = declared.ret_type(self.db);
        let mut arguments = returned.type_arguments();
        let (Some(_), Some(error)) = (arguments.next(), arguments.next()) else { return };
        if !self.is_library_adt(&returned, "Result") || error.contains_unknown() {
            return;
        }
        let Ok(layout) = error.layout(self.db) else { return };
        if layout.size() >= LARGE_ERROR {
            self.note(written.syntax(), format!("large-error:{}", layout.size()));
        }
    }

    /// `renamed-param:<name in the trait>` on each parameter of a trait method implementation that
    /// is named otherwise than in the declaration of the trait.
    fn renamed_parameters(&mut self, function: &ast::Fn, declared: hir::Function) {
        let Some(owner) = declared.as_assoc_item(self.db).and_then(|item| item.implemented_trait(self.db)) else { return };
        if is_library(self.db, owner.module(self.db).krate(self.db)) && FREE_PARAMETER_NAMES.contains(&owner.name(self.db).as_str()) {
            return;
        }
        let name = declared.name(self.db);
        let in_trait = owner.items(self.db).into_iter().find_map(|item| match item {
            hir::AssocItem::Function(candidate) if candidate.name(self.db) == name => Some(candidate),
            _ => None,
        });
        let Some(declaration) = in_trait.and_then(|candidate| candidate.source(self.db)) else { return };
        let (Some(own), Some(original)) = (function.param_list(), declaration.value.param_list()) else { return };
        let originals: Vec<Option<String>> = original.params().map(|param| written_name(param.pat())).collect();
        let owns: Vec<ast::Param> = own.params().collect();
        if originals.len() != owns.len() {
            return;
        }
        for (param, default) in owns.iter().zip(originals) {
            let Some(pattern) = param.pat() else { continue };
            let current = written_name(Some(pattern.clone()));
            if let (Some(default), Some(current)) = (default, current) && default != current {
                self.note(pattern.syntax(), format!("renamed-param:{default}"));
            }
        }
    }
}

/// What a shared reference holds.
fn shared_inner<'db>(ty: &hir::Type<'db>) -> Option<hir::Type<'db>> {
    ty.as_reference().filter(|(_, mutability)| *mutability == hir::Mutability::Shared).map(|(inner, _)| inner)
}

/// The name a parameter pattern gives, when it is a plain name that is not `_` or starts with `_`.
fn written_name(pattern: Option<ast::Pat>) -> Option<String> {
    let ast::Pat::IdentPat(binding) = pattern? else { return None };
    let name = binding.name()?.text().to_string();
    (!name.starts_with('_')).then_some(name)
}
