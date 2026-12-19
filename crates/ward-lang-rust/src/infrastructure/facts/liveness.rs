//! The clones nothing reads again, decided on the compiler's MIR of a function (#1291): the last
//! `.clone()` of a local, or of a field of a local struct, after which no path of the function reads
//! the value or anything that borrows from it. Only a function that holds such a candidate call is
//! lowered; a body the analyzer cannot lower, or that suspends (an `async` body), is left without a
//! note and the run says so with `--verbose`, so the rule stays silent there.
use super::usage::{owned_clone, used_mutably};
use ra_ap_hir::{self as hir, InFile, Semantics, db::HirDatabase};
use ra_ap_hir_def::{DefWithBodyId, expr_store::Body, hir::ExprOrPatId};
use ra_ap_hir_ty::{
    InferBodyId,
    mir::{BasicBlockId, LocalId, MirBody, MirSpan, Operand, OperandKind, PlaceElem, ProjectionElem, Rvalue, StatementKind, StoredPlace, TerminatorKind},
    next_solver::{GenericArgKind, Ty},
};
use ra_ap_ide_db::{RootDatabase, famous_defs::FamousDefs};
use ra_ap_syntax::ast::HasArgList;
use ra_ap_syntax::{AstNode, SyntaxKind, SyntaxNode, TextRange, ast};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::Span;
use ward_analysis_api::domain::types::UnitTypeFacts;

/// The note of a clone after which nothing reads the cloned value.
const REDUNDANT_CLONE: &str = "usage:redundant-clone";

/// The notes of the unit whose text is `text`, by the key of the span they are given at.
pub(super) fn read(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, text: &str, root: &SyntaxNode) -> BTreeMap<String, Vec<String>> {
    let mut notes: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for function in root.descendants().filter_map(ast::Fn::cast) {
        let candidates = candidates(sema, db, &function);

        if candidates.is_empty() {
            continue;
        }
        for range in unread_after(sema, db, &function, &candidates) {
            let bytes = usize::from(range.start())..usize::from(range.end());
            if let Ok(span) = Span::from_byte_range(text, bytes) {
                notes.entry(UnitTypeFacts::key(&span)).or_default().push(REDUNDANT_CLONE.to_owned());
            }
        }
    }
    notes
}

/// The `x.clone()` and `x.field.clone()` calls of the function's own body (not of a closure, an
/// `async` block or a nested function) that clone an owned value of the same type.
fn candidates(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, function: &ast::Fn) -> Vec<ast::MethodCallExpr> {
    let Some(body) = function.body() else { return Vec::new() };
    body.syntax()
        .descendants()
        .filter_map(ast::MethodCallExpr::cast)
        .filter(|call| call.name_ref().is_some_and(|name| name.text() == "clone") && call.arg_list().is_some_and(|list| list.args().next().is_none()))
        .filter(|call| call.receiver().is_some_and(|receiver| is_place(&receiver)) && in_own_body(call.syntax(), function.syntax()))
        .filter(|call| owned_clone(sema, db, call) && !used_mutably(sema, db, call))
        .collect()
}

/// A local, or a field (of a field ...) of a local: a place that moving would take out of the local.
fn is_place(expr: &ast::Expr) -> bool {
    match expr {
        ast::Expr::PathExpr(path) => path.path().is_some_and(|path| path.qualifier().is_none()),
        ast::Expr::FieldExpr(field) => field.expr().is_some_and(|inner| is_place(&inner)),
        _ => false,
    }
}

/// Whether `node` runs in the function's own body, in an order the MIR keeps: not in a closure, an
/// `async` block, a macro call, or a struct expression with a `..base` (the analyzer lowers the base
/// before the fields, the compiler after them).
fn in_own_body(node: &SyntaxNode, function: &SyntaxNode) -> bool {
    node.ancestors().take_while(|up| up != function).all(|up| {
        let spreads = ast::RecordExpr::cast(up.clone()).is_some_and(|record| record.record_expr_field_list().is_some_and(|list| list.spread().is_some()));
        !spreads && !matches!(up.kind(), SyntaxKind::CLOSURE_EXPR | SyntaxKind::FN | SyntaxKind::MACRO_CALL) && !ast::BlockExpr::cast(up).is_some_and(|block| block.async_token().is_some() || block.const_token().is_some())
    })
}

/// The ranges of the candidate calls after which nothing reads the cloned place.
fn unread_after(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, function: &ast::Fn, candidates: &[ast::MethodCallExpr]) -> Vec<TextRange> {
    let Some(def) = sema.to_def(function) else { return Vec::new() };
    let Ok(id) = DefWithBodyId::try_from(hir::DefWithBody::from(def)) else { return Vec::new() };
    hir::attach_db(db, || {
        let lowered = db.mir_body(InferBodyId::DefWithBodyId(id));
        let Ok(mir) = lowered else {
            log::debug!("event=redundant_clone_skipped reason=mir-unavailable candidates={}", candidates.len());
            return Vec::new();
        };
        if suspends(mir) {
            log::debug!("event=redundant_clone_skipped reason=suspending-body candidates={}", candidates.len());
            return Vec::new();
        }
        let (_, map) = Body::with_source_map(db, id);
        let flow = Flow { mir };
        let mut found = Vec::new();
        for call in candidates {
            let expression = ast::Expr::from(call.clone());
            let at = InFile::new(sema.hir_file_for(call.syntax()), &expression);
            let Some(ExprOrPatId::ExprId(expr)) = map.node_expr(at) else { continue };
            let Some(clone) = flow.clone_at(expr) else {
                log::debug!("event=redundant_clone_skipped reason=call-not-in-mir");
                continue;
            };
            if flow.movable(sema, db, call, &clone) && flow.unread(&clone) {
                found.push(call.syntax().text_range());
            }
        }
        found
    })
}

fn suspends(mir: &MirBody<'_>) -> bool {
    mir.basic_blocks.iter().any(|(_, block)| block.terminator.as_ref().is_some_and(|end| matches!(end.kind, TerminatorKind::Yield { .. } | TerminatorKind::CoroutineDrop)))
}

/// A `clone` call of the MIR: where it is and the place it borrows.
struct CloneCall {
    target: BasicBlockId,
    /// The temporary that holds the borrow passed to `clone`.
    borrow: LocalId,
    /// The cloned place.
    place: StoredPlace,
}

struct Flow<'a, 'db> {
    mir: &'a MirBody<'db>,
}

impl<'db> Flow<'_, 'db> {
    /// The call of the expression `expr`, when it passes the borrow of a place in a temporary.
    fn clone_at(&self, expr: ra_ap_hir_def::hir::ExprId) -> Option<CloneCall> {
        for (_, data) in self.mir.basic_blocks.iter() {
            let Some(end) = &data.terminator else { continue };
            let TerminatorKind::Call { args, target: Some(target), .. } = &end.kind else { continue };
            if end.span != MirSpan::ExprId(expr) {
                continue;
            }
            let [Operand { kind: OperandKind::Move(argument) | OperandKind::Copy(argument), .. }] = &**args else { return None };
            if !argument.projection.is_empty() {
                return None;
            }
            let borrowed = data.statements.iter().rev().find_map(|statement| match &statement.kind {
                StatementKind::Assign(into, Rvalue::Ref(_, place)) if into.local == argument.local && into.projection.is_empty() => Some(place.clone()),
                _ => None,
            })?;
            return Some(CloneCall { target: *target, borrow: argument.local, place: borrowed });
        }
        None
    }

    /// Whether the borrowed place can be moved out in place of the clone: a binding of the function,
    /// reached by fields only, whose type has no `Drop` of its own when a field is taken out of it.
    fn movable(&self, sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, call: &ast::MethodCallExpr, clone: &CloneCall) -> bool {
        let place = &clone.place;
        let fields_only = place.projection.as_slice().iter().all(|step| matches!(step, ProjectionElem::Field(_)));
        let binding = self.mir.local_to_binding_map().get(place.local).is_some();
        let ty = self.mir.locals[place.local].ty.as_ref();
        if !fields_only || !binding || ty.is_ref() || ty.is_raw_ptr() {
            return false;
        }
        place.projection.is_empty() || whole_has_no_drop(sema, db, call)
    }

    /// Whether no path from the call reads the place, or anything that borrows from it, again.
    fn unread(&self, clone: &CloneCall) -> bool {
        let tainted = self.borrowers(clone);
        let mut seen = BTreeSet::new();
        let mut pending = vec![clone.target];
        while let Some(block) = pending.pop() {
            if !seen.insert(block.into_raw().into_u32()) {
                continue;
            }
            let data = &self.mir.basic_blocks[block];
            for statement in &data.statements {
                if self.reads_in_statement(&statement.kind, clone, &tainted) {
                    return false;
                }
            }
            let Some(end) = &data.terminator else { continue };
            if self.reads_in_terminator(&end.kind, clone, &tainted) {
                return false;
            }
            pending.extend(successors(&end.kind));
        }
        true
    }

    fn touches(&self, place: &StoredPlace, clone: &CloneCall, tainted: &BTreeSet<u32>) -> bool {
        mentions(place).any(|(local, projection)| {
            tainted.contains(&local.into_raw().into_u32()) || (local == clone.place.local && overlaps(projection, clone.place.projection.as_slice()))
        })
    }

    fn reads_in_statement(&self, kind: &StatementKind, clone: &CloneCall, tainted: &BTreeSet<u32>) -> bool {
        match kind {
            StatementKind::Assign(into, value) => self.touches(into, clone, tainted) || rvalue_places(value).any(|place| self.touches(place, clone, tainted)),
            StatementKind::FakeRead(place) | StatementKind::Deinit(place) => self.touches(place, clone, tainted),
            StatementKind::StorageLive(_) | StatementKind::StorageDead(_) | StatementKind::Nop => false,
        }
    }

    fn reads_in_terminator(&self, kind: &TerminatorKind, clone: &CloneCall, tainted: &BTreeSet<u32>) -> bool {
        match kind {
            // The drop at the end of a scope is not a read of the value, but dropping a value that holds a borrow of it is.
            TerminatorKind::Drop { place, .. } => place.projection.is_empty() && place.local != clone.place.local && tainted.contains(&place.local.into_raw().into_u32()) && !self.mir.locals[place.local].ty.as_ref().is_ref(),
            other => terminator_places(other).iter().any(|place| self.touches(place, clone, tainted)),
        }
    }

    /// The locals that may hold a borrow of the cloned place, found over the whole function: the
    /// temporaries borrowing it, and every local a value that holds such a borrow reaches.
    fn borrowers(&self, clone: &CloneCall) -> BTreeSet<u32> {
        let mut tainted: BTreeSet<u32> = BTreeSet::new();
        let mut origins: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
        let id = |local: LocalId| local.into_raw().into_u32();
        let statements: Vec<(&StoredPlace, &Rvalue)> = self.mir.basic_blocks.iter().flat_map(|(_, block)| block.statements.iter()).filter_map(|statement| match &statement.kind {
            StatementKind::Assign(into, value) => Some((into, value)),
            _ => None,
        }).collect();
        for (into, value) in &statements {
            if let Rvalue::Ref(_, place) = value {
                origins.entry(id(into.local)).or_default().insert(id(place.local));
                if into.local != clone.borrow && place.local == clone.place.local && overlaps(place.projection.as_slice(), clone.place.projection.as_slice()) {
                    tainted.insert(id(into.local));
                }
            }
        }
        let calls: Vec<(Vec<&StoredPlace>, &StoredPlace)> = self.mir.basic_blocks.iter().filter_map(|(_, block)| match block.terminator.as_ref().map(|end| &end.kind) {
            Some(TerminatorKind::Call { func, args, destination, .. }) => Some((std::iter::once(func).chain(args.iter()).filter_map(operand_place).collect(), destination)),
            _ => None,
        }).collect();
        loop {
            let before = (tainted.len(), origins.values().map(BTreeSet::len).sum::<usize>());
            for (into, value) in &statements {
                let operands: Vec<&StoredPlace> = rvalue_places(value).collect();
                if matches!(value, Rvalue::Use(_) | Rvalue::Cast(..) | Rvalue::CopyForDeref(_)) {
                    let inherited: BTreeSet<u32> = operands.iter().flat_map(|place| origins.get(&id(place.local)).into_iter().flatten().copied()).collect();
                    origins.entry(id(into.local)).or_default().extend(inherited);
                }
                self.spread(into, &operands, &mut tainted, &origins);
            }
            for (operands, destination) in &calls {
                self.spread(destination, operands, &mut tainted, &origins);
            }
            if before == (tainted.len(), origins.values().map(BTreeSet::len).sum::<usize>()) {
                return tainted;
            }
        }
    }

    /// A value computed from `operands` is written to `into`: when an operand holds the borrow, so
    /// does the destination if its type can hold one, and so does what the other operands borrow from.
    fn spread(&self, into: &StoredPlace, operands: &[&StoredPlace], tainted: &mut BTreeSet<u32>, origins: &BTreeMap<u32, BTreeSet<u32>>) {
        let id = |local: LocalId| local.into_raw().into_u32();
        if !operands.iter().any(|place| tainted.contains(&id(place.local))) {
            return;
        }
        if holds_borrows(self.mir.locals[into.local].ty.as_ref()) {
            tainted.insert(id(into.local));
        }
        let writes_through = into.projection.as_slice().iter().any(|step| matches!(step, ProjectionElem::Deref));
        let reached = operands.iter().map(|place| id(place.local)).filter(|local| !tainted.contains(local)).chain(writes_through.then(|| id(into.local)));
        let sources: Vec<u32> = reached.flat_map(|local| origins.get(&local).into_iter().flatten().copied().collect::<Vec<_>>()).collect();
        tainted.extend(sources);
    }
}

/// Whether the type of the cloned place, a struct, has no `Drop` of its own: a field of a type that
/// has one cannot be moved out of it.
fn whole_has_no_drop(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, call: &ast::MethodCallExpr) -> bool {
    let Some(mut base) = call.receiver() else { return false };
    let mut owners = Vec::new();
    while let ast::Expr::FieldExpr(field) = &base {
        let Some(inner) = field.expr() else { return false };
        owners.push(inner.clone());
        base = inner;
    }
    let Some(krate) = sema.scope(call.syntax()).map(|scope| scope.module().krate(db)) else { return false };
    let Some(drop) = FamousDefs(sema, krate).core_ops_Drop() else { return false };
    owners.iter().all(|owner| sema.type_of_expr(owner).is_some_and(|info| !info.original.contains_unknown() && !info.original.is_reference() && !info.original.impls_trait(db, drop, &[])))
}

/// Whether a value of this type may hold a borrow: it is not made of plain data.
fn holds_borrows(ty: Ty<'_>) -> bool {
    ty.walk().any(|part| match part.kind() {
        GenericArgKind::Type(inner) => !(inner.is_scalar() || inner.is_str() || inner.is_unit() || inner.is_never() || inner.is_array() || inner.is_slice() || inner.is_tuple() || inner.as_adt().is_some()),
        GenericArgKind::Lifetime(_) => true,
        GenericArgKind::Const(_) => false,
    })
}

/// Whether two places of one local overlap: one is the other or inside it.
fn overlaps(first: &[PlaceElem], second: &[PlaceElem]) -> bool {
    first.starts_with(second) || second.starts_with(first)
}

/// The local of a place and what it is reached by, then the locals its projection indexes by.
fn mentions(place: &StoredPlace) -> impl Iterator<Item = (LocalId, &[PlaceElem])> {
    let indexes = place.projection.as_slice().iter().filter_map(|step| match step {
        ProjectionElem::Index(local) => Some((*local, &[][..])),
        _ => None,
    });
    std::iter::once((place.local, place.projection.as_slice())).chain(indexes)
}

fn operand_place(operand: &Operand) -> Option<&StoredPlace> {
    match &operand.kind {
        OperandKind::Copy(place) | OperandKind::Move(place) => Some(place),
        OperandKind::Constant { .. } | OperandKind::Allocation { .. } | OperandKind::Static(_) => None,
    }
}

/// The places an rvalue reads.
fn rvalue_places(value: &Rvalue) -> Box<dyn Iterator<Item = &StoredPlace> + '_> {
    match value {
        Rvalue::Use(operand) | Rvalue::Repeat(operand, _) | Rvalue::Cast(_, operand, _) | Rvalue::UnaryOp(_, operand) => Box::new(operand_place(operand).into_iter()),
        Rvalue::Ref(_, place) | Rvalue::Len(place) | Rvalue::Discriminant(place) | Rvalue::CopyForDeref(place) => Box::new(std::iter::once(place)),
        Rvalue::CheckedBinaryOp(_, left, right) => Box::new(operand_place(left).into_iter().chain(operand_place(right))),
        Rvalue::Aggregate(_, operands) => Box::new(operands.iter().filter_map(operand_place)),
        Rvalue::ThreadLocalRef(never) => match *never {},
        Rvalue::AddressOf(never) => match *never {},
        Rvalue::BinaryOp(never) => match *never {},
        Rvalue::NullaryOp(never) => match *never {},
    }
}

/// The places a terminator reads or writes, a scope-end drop aside.
fn terminator_places(kind: &TerminatorKind) -> Vec<&StoredPlace> {
    match kind {
        TerminatorKind::SwitchInt { discr, .. } => operand_place(discr).into_iter().collect(),
        TerminatorKind::Call { func, args, destination, .. } => std::iter::once(func).chain(args.iter()).filter_map(operand_place).chain(std::iter::once(destination)).collect(),
        TerminatorKind::DropAndReplace { place, value, .. } => std::iter::once(place).chain(operand_place(value)).collect(),
        TerminatorKind::Assert { cond, .. } => operand_place(cond).into_iter().collect(),
        TerminatorKind::Yield { value, resume_arg, .. } => operand_place(value).into_iter().chain(std::iter::once(resume_arg)).collect(),
        TerminatorKind::Goto { .. } | TerminatorKind::UnwindResume | TerminatorKind::Abort | TerminatorKind::Return | TerminatorKind::Unreachable | TerminatorKind::Drop { .. } | TerminatorKind::CoroutineDrop | TerminatorKind::FalseEdge { .. } | TerminatorKind::FalseUnwind { .. } => Vec::new(),
    }
}

fn successors(kind: &TerminatorKind) -> Vec<BasicBlockId> {
    match kind {
        TerminatorKind::Goto { target } => vec![*target],
        TerminatorKind::SwitchInt { targets, .. } => targets.all_targets().to_vec(),
        TerminatorKind::Drop { target, unwind, .. } | TerminatorKind::DropAndReplace { target, unwind, .. } => std::iter::once(*target).chain(*unwind).collect(),
        TerminatorKind::Call { target, cleanup, .. } => target.iter().chain(cleanup.iter()).copied().collect(),
        TerminatorKind::Assert { target, cleanup, .. } => std::iter::once(*target).chain(*cleanup).collect(),
        TerminatorKind::Yield { resume, drop, .. } => std::iter::once(*resume).chain(*drop).collect(),
        TerminatorKind::FalseEdge { real_target, imaginary_target } => vec![*real_target, *imaginary_target],
        TerminatorKind::FalseUnwind { real_target, unwind } => std::iter::once(*real_target).chain(*unwind).collect(),
        TerminatorKind::UnwindResume | TerminatorKind::Abort | TerminatorKind::Return | TerminatorKind::Unreachable | TerminatorKind::CoroutineDrop => Vec::new(),
    }
}
