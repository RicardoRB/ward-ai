//! The value of a constant expression: literals, `const` fields and locals, `A.B` constants of
//! the types the project declares, parentheses, unary minus and `+`, `-` and `*` of two values.
//! A name is a constant only when nothing else can be what it names.

use super::calls::NameKind;
use super::{Ctx, DEPTH, MemberCtx, TypeCtx, Typer, Written};
use crate::domain::types::consts::{self, combine, literal_value, negate};
use crate::domain::types::expr::{Head, TypeExpr};
use crate::domain::types::members::key_of;
use crate::domain::types::model::{Const, Decl, Member, Part};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::ConstantValue;

const INTEGRAL: [&str; 8] = ["System.SByte", "System.Byte", "System.Int16", "System.UInt16", "System.Int32", "System.UInt32", "System.Int64", "System.UInt64"];

impl Typer<'_> {
    /// The value of the expression `node` when it is a constant.
    pub(super) fn constant(&self, node: &SyntaxNode, ctx: Ctx<'_>) -> Option<ConstantValue> {
        ctx.ty?;
        self.eval(&consts::of(node)?, ctx, DEPTH)
    }

    fn eval(&self, found: &Const, ctx: Ctx<'_>, depth: usize) -> Option<ConstantValue> {
        let depth = depth.checked_sub(1)?;
        match found {
            Const::Name(name) => self.constant_name(name, ctx, depth),
            Const::Path(path) => self.constant_path(path, ctx, depth),
            Const::Op(op, left, right) => combine(*op, self.eval(left, ctx, depth)?, self.eval(right, ctx, depth)?),
            Const::Neg(operand) => negate(self.eval(operand, ctx, depth)?),
            literal => literal_value(literal),
        }
    }

    /// A name used on its own: a `const` local, or a `const` field of the type, what it inherits or the types around it.
    fn constant_name(&self, name: &str, ctx: Ctx<'_>, depth: usize) -> Option<ConstantValue> {
        let (ty, member) = (ctx.ty?, ctx.member?);
        if member.declared.contains_key(name) {
            return self.constant_local(name, ctx, depth);
        }
        if !self.index.has_constant(name) || ty.part.primary.iter().any(|parameter| parameter == name) {
            return None;
        }
        for owner in std::iter::once(ty.key).chain(ty.part.outer.iter().rev().map(String::as_str)) {
            if let Some((decl, part, field)) = self.index.variable(owner, name) {
                return self.field_value(decl, part, field, depth);
            }
            if self.owner_is_opaque(owner) {
                return None;
            }
        }
        None
    }

    fn constant_local(&self, name: &str, ctx: Ctx<'_>, depth: usize) -> Option<ConstantValue> {
        let member = ctx.member?;
        let mut hits = member.locals.iter().filter(|local| local.name == name);
        let local = hits.next()?;
        let alone = hits.next().is_none() && local.constant && member.declared.get(name) == Some(&1) && member.params.iter().all(|(declared, _)| declared != name);
        let Written::Type(Some(written)) = &local.written else { return None };
        if !alone {
            return None;
        }
        coerce(self.eval(&consts::of(local.init?)?, ctx, depth)?, written)
    }

    /// `Type.Name`, where `Type` is a type the project declares.
    fn constant_path(&self, path: &[String], ctx: Ctx<'_>, depth: usize) -> Option<ConstantValue> {
        let (last, owner) = path.split_last()?;
        if !self.index.has_constant(last) || !matches!(self.name_kind(owner.first()?, ctx), NameKind::NotVariable) {
            return None;
        }
        let typed = self.index.resolve(&TypeExpr::from_text(&owner.join("."))?, &Self::at(ctx)?)?;
        let (decl, part, field) = self.index.variable(&typed.decl?, last)?;
        self.field_value(decl, part, field, depth)
    }

    /// The value of a `const` field, read where its type declares it.
    fn field_value(&self, decl: &Decl, part: &Part, member: &Member, depth: usize) -> Option<ConstantValue> {
        if !member.mods.contains("const") {
            return None;
        }
        let key = key_of(decl);
        let empty = MemberCtx::empty();
        let at = Ctx { ty: Some(TypeCtx { key: &key, part }), member: Some(&empty), setter: false };
        coerce(self.eval(member.value.as_ref()?, at, depth)?, member.ty.as_ref()?)
    }

    /// The value of the initialiser of a constant declared with the type `written`.
    pub(super) fn declared_constant(&self, initializer: &SyntaxNode, written: Option<&TypeExpr>, ctx: Ctx<'_>) -> Option<ConstantValue> {
        coerce(self.constant(initializer, ctx)?, written?)
    }
}

/// The value a constant of the declared type holds: an integer written for a `double` is a double.
fn coerce(value: ConstantValue, declared: &TypeExpr) -> Option<ConstantValue> {
    let Head::Keyword(system, _) = &declared.head else { return None };
    if declared.nullable || declared.arrays > 0 {
        return None;
    }
    match (*system, value) {
        ("System.String", text @ ConstantValue::Text(_)) | ("System.Boolean", text @ ConstantValue::Bool(_)) => Some(text),
        ("System.Double" | "System.Single", ConstantValue::Long(number)) => Some(ConstantValue::Double(number as f64)),
        ("System.Double" | "System.Single", real @ ConstantValue::Double(_)) => Some(real),
        (name, whole @ ConstantValue::Long(_)) if INTEGRAL.contains(&name) => Some(whole),
        _ => None,
    }
}
