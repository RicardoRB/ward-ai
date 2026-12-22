//! The value of an argument of `min` or `max` (#1327): literals, signs, parentheses, arithmetic
//! and the `const` and immutable `static` items of the project and its libraries, wherever they
//! are declared. It is what tells whether two bounds are in order. Anything else has no value.
use super::constants::{self, Number};
use ra_ap_hir::{self as hir, AsAssocItem, HirDisplay, ModuleDef, PathResolution, Semantics};
use ra_ap_ide_db::RootDatabase;
use ra_ap_syntax::{AstNode, ast};
use ward_analysis_api::domain::types::ConstantValue;

/// The value of `expr` when it is the argument of a `min` or `max` call.
pub(super) fn of_argument(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, expr: &ast::Expr) -> Option<ConstantValue> {
    let list = expr.syntax().parent().and_then(ast::ArgList::cast)?;
    let call = list.syntax().parent().and_then(ast::MethodCallExpr::cast)?;
    let name = call.name_ref()?;
    matches!(name.text().to_string().as_str(), "min" | "max").then(|| value(sema, db, expr))?
}

fn value(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, expr: &ast::Expr) -> Option<ConstantValue> {
    match expr {
        ast::Expr::Literal(_) => match constants::evaluate(expr)?.number {
            Number::Integer(amount) => i64::try_from(amount).ok().map(ConstantValue::Long),
            Number::Float(digits) => digits.parse().ok().map(ConstantValue::Double),
        },
        ast::Expr::ParenExpr(inner) => value(sema, db, &inner.expr()?),
        ast::Expr::PrefixExpr(prefix) if prefix.op_kind() == Some(ast::UnaryOp::Neg) => match value(sema, db, &prefix.expr()?)? {
            ConstantValue::Long(amount) => amount.checked_neg().map(ConstantValue::Long),
            ConstantValue::Double(amount) => Some(ConstantValue::Double(-amount)),
            ConstantValue::Text(_) | ConstantValue::Bool(_) => None,
        },
        ast::Expr::BinExpr(binary) => arithmetic(sema, db, binary),
        ast::Expr::PathExpr(path) => named(sema, db, &path.path()?),
        _ => None,
    }
}

fn arithmetic(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, binary: &ast::BinExpr) -> Option<ConstantValue> {
    let Some(ast::BinaryOp::ArithOp(operation)) = binary.op_kind() else { return None };
    match (value(sema, db, &binary.lhs()?)?, value(sema, db, &binary.rhs()?)?) {
        (ConstantValue::Long(left), ConstantValue::Long(right)) => integers(operation, left, right).map(ConstantValue::Long),
        (ConstantValue::Double(left), ConstantValue::Double(right)) => floats(operation, left, right).map(ConstantValue::Double),
        _ => None,
    }
}

fn integers(operation: ast::ArithOp, left: i64, right: i64) -> Option<i64> {
    match operation {
        ast::ArithOp::Add => left.checked_add(right),
        ast::ArithOp::Sub => left.checked_sub(right),
        ast::ArithOp::Mul => left.checked_mul(right),
        ast::ArithOp::Div => left.checked_div(right),
        ast::ArithOp::Rem => left.checked_rem(right),
        ast::ArithOp::Shl | ast::ArithOp::Shr | ast::ArithOp::BitXor | ast::ArithOp::BitOr | ast::ArithOp::BitAnd => None,
    }
}

fn floats(operation: ast::ArithOp, left: f64, right: f64) -> Option<f64> {
    match operation {
        ast::ArithOp::Add => Some(left + right),
        ast::ArithOp::Sub => Some(left - right),
        ast::ArithOp::Mul => Some(left * right),
        ast::ArithOp::Div => Some(left / right),
        ast::ArithOp::Rem => Some(left % right),
        ast::ArithOp::Shl | ast::ArithOp::Shr | ast::ArithOp::BitXor | ast::ArithOp::BitOr | ast::ArithOp::BitAnd => None,
    }
}

/// The value of the `const` or immutable `static` that `path` names. A constant of a trait has
/// none: an implementation may give another one.
fn named(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, path: &ast::Path) -> Option<ConstantValue> {
    let PathResolution::Def(definition) = sema.resolve_path(path)? else { return None };
    let (ty, evaluated) = match definition {
        ModuleDef::Const(constant) => {
            let container = constant.as_assoc_item(db).map(|item| item.container(db));
            if matches!(container, Some(hir::AssocItemContainer::Trait(_))) {
                return None;
            }
            (constant.ty(db), constant.eval(db).ok()?)
        }
        ModuleDef::Static(item) if !item.is_mut(db) => (item.ty(db), item.eval(db).ok()?),
        _ => return None,
    };
    let krate = sema.scope(path.syntax())?.module().krate(db);
    let written = evaluated.render(db, krate.to_display_target(db));
    let builtin = ty.as_builtin()?;
    if builtin.is_float() {
        written.parse().ok().map(ConstantValue::Double)
    } else if builtin.is_int() || builtin.is_uint() {
        written.parse().ok().map(ConstantValue::Long)
    } else {
        log::debug!("event=rust_bound_not_a_number value_type={}", ty.display(db, krate.to_display_target(db)));
        None
    }
}
