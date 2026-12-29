//! What a function of the same file does with a collection it is given by `&mut` (#1291): when it
//! only adds to it, passing a collection to it is not a read of the collection. The summary is read
//! off the callee's own body, and only for a callee declared in this file: a callee of another file
//! leaves the call a read, so the lint stays silent there.
use super::large::File as LeftFile;
use super::usage::{bindings, captured_in_text, is_library, local_path, method_name, name_of, plain, receiver_of, spelled, uses_of, WRITES};
use ra_ap_hir::{self as hir, AssocItemContainer, AsAssocItem, HasSource, ModuleDef, PathResolution, Semantics};
use ra_ap_ide_db::RootDatabase;
use ra_ap_syntax::{AstNode, SyntaxToken, ast};

const COLLECTIONS: [&str; 7] = ["Vec", "VecDeque", "HashMap", "HashSet", "BTreeMap", "BTreeSet", "BinaryHeap"];

/// Whether the mention `token` is `&mut name` given as an argument to a function of this file that
/// only adds to that parameter. `left_out` are the bodies of the file that the database does not hold,
/// which say nothing about what a function does.
pub(super) fn handed_to_a_writer(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, token: &SyntaxToken, left_out: Option<&LeftFile>) -> bool {
    let Some(path) = local_path(token) else { return false };
    let Some(borrow) = path.syntax().parent().and_then(ast::RefExpr::cast) else { return false };
    if borrow.mut_token().is_none() || borrow.raw_token().is_some() {
        return false;
    }
    let Some(arguments) = borrow.syntax().parent().and_then(ast::ArgList::cast) else { return false };
    let Some(index) = arguments.args().position(|argument| argument.syntax() == borrow.syntax()) else { return false };
    let Some(call) = arguments.syntax().parent() else { return false };
    let callee = if let Some(call) = ast::CallExpr::cast(call.clone()) {
        let Some(ast::Expr::PathExpr(target)) = call.expr() else { return false };
        match target.path().and_then(|path| sema.resolve_path(&path)) {
            Some(PathResolution::Def(ModuleDef::Function(function))) => function,
            _ => return false,
        }
    } else if let Some(call) = ast::MethodCallExpr::cast(call) {
        let Some(function) = sema.resolve_method_call(&call) else { return false };
        function
    } else {
        return false;
    };
    let unseen = left_out.is_some_and(|bodies| callee.source(db).is_some_and(|source| bodies.blanks(source.value.syntax().text_range().start().into())));
    !unseen && only_adds_to(sema, db, token, callee, index)
}

/// Whether `callee` is a plain function or inherent method of the file of `mention`, whose
/// parameter number `index` is a `&mut` standard collection that the body only adds to.
fn only_adds_to(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, mention: &SyntaxToken, callee: hir::Function, index: usize) -> bool {
    if matches!(callee.as_assoc_item(db).map(|item| item.container(db)), Some(AssocItemContainer::Trait(_))) {
        return false;
    }
    let Some(source) = callee.source(db) else { return false };
    let Some(here) = mention.parent().map(|node| sema.hir_file_for(&node)) else { return false };
    if source.file_id != here {
        return false;
    }
    let Some(parameter) = callee.params_without_self(db).into_iter().nth(index) else { return false };
    let held = parameter.ty();
    let owned = held.as_reference().map(|_| held.strip_references());
    let std_collection = owned.is_some_and(|ty| ty.as_adt().is_some_and(|adt| COLLECTIONS.contains(&adt.name(db).as_str()) && is_library(db, adt.module(db).krate(db))));
    let function = source.value;
    let Some(ast::Pat::IdentPat(pattern)) = function.param_list().and_then(|list| list.params().nth(index)).and_then(|param| param.pat()) else { return false };
    let Some(body) = function.body() else { return false };
    let name = name_of(&pattern);
    let alone = bindings(function.syntax(), &name).len() == 1 && !captured_in_text(function.syntax(), &name);
    let uses = uses_of(body.syntax(), &name, &pattern);
    let only_writes = uses.iter().all(|token| {
        let call = local_path(token).and_then(|path| receiver_of(&path));
        call.is_some_and(|call| WRITES.contains(&method_name(&call).as_str()) && call.syntax().parent().is_some_and(|parent| ast::ExprStmt::can_cast(parent.kind())))
    });
    std_collection && plain(&pattern) && alone && only_writes && spelled(body.syntax(), &name).len() == uses.len()
}
