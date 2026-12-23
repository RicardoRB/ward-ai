//! What a member of a union is at run time: the literal it is, and the `typeof` it gives. A member
//! that names what has no declaration here is neither.

use super::Typer;
use crate::domain::types::instantiate::{Subst, apply};
use crate::domain::types::literals::starts_number;
use crate::domain::types::members::substitution;
use crate::domain::types::model::{DeclKind, TsType};
use crate::domain::types::refs::{bases, sym_of_type};

/// How many aliases a union is read through.
const MAX_DEPTH: usize = 8;

/// The `typeof` of a member, `null` apart.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    String,
    Number,
    Boolean,
    Bigint,
    Undefined,
    Null,
    Object,
    Function,
}

impl Kind {
    pub(super) const fn type_name(self) -> &'static str {
        match self {
            Self::String => "string",
            Self::Number => "number",
            Self::Boolean => "boolean",
            Self::Bigint => "bigint",
            Self::Undefined => "undefined",
            Self::Null | Self::Object => "object",
            Self::Function => "function",
        }
    }
}

pub(super) fn nullish(value: &str) -> bool {
    matches!(value, "null" | "undefined")
}

/// The `typeof` of a literal.
pub(super) fn literal_kind(value: &str) -> Option<Kind> {
    match value {
        "null" => Some(Kind::Null),
        "undefined" => Some(Kind::Undefined),
        "true" | "false" => Some(Kind::Boolean),
        _ if value.starts_with('"') => Some(Kind::String),
        _ if starts_number(value.strip_prefix('-').unwrap_or(value)) => Some(if value.ends_with('n') { Kind::Bigint } else { Kind::Number }),
        _ => None,
    }
}

/// The value `member` is, with double quotes: a literal, `null`, `undefined` or a member of an enum.
pub(super) fn literal(member: &TsType) -> Option<String> {
    let TsType::Named(name, args, reference) = member else { return None };
    if !args.is_empty() {
        return None;
    }
    let enum_member = reference.is_none() && name.contains('.') && !name.starts_with('"');
    (literal_kind(name).is_some() || enum_member).then(|| name.clone())
}

pub(super) fn kind_of(member: &TsType) -> Option<Kind> {
    match member {
        TsType::Arr(_) | TsType::Tuple(_) | TsType::Obj(_) | TsType::Inter(_) => Some(Kind::Object),
        TsType::Fn(_) => Some(Kind::Function),
        TsType::Named(name, _, _) => match name.as_str() {
            "string" => Some(Kind::String),
            "number" => Some(Kind::Number),
            "boolean" => Some(Kind::Boolean),
            "bigint" => Some(Kind::Bigint),
            "void" => Some(Kind::Undefined),
            "object" => Some(Kind::Object),
            written => literal_kind(written).or_else(|| declared_object(member)),
        },
        TsType::Union(_) | TsType::Typeof(..) | TsType::Unknown => None,
    }
}

fn declared_object(member: &TsType) -> Option<Kind> {
    let sym = sym_of_type(member)?;
    (!sym.of(DeclKind::Class).is_empty() || !sym.of(DeclKind::Interface).is_empty()).then_some(Kind::Object)
}

impl Typer<'_> {
    /// The members of a union, read through its aliases; an enum is its members.
    pub(super) fn expand(&self, ty: &TsType, depth: usize) -> Vec<TsType> {
        if let TsType::Union(members) = ty {
            return members.iter().flat_map(|member| self.expand(member, depth + 1)).collect();
        }
        let Some(sym) = sym_of_type(ty).filter(|_| depth < MAX_DEPTH) else { return vec![ty.clone()] };
        if let Some(alias) = sym.of(DeclKind::Alias).first() {
            let args = if let TsType::Named(_, args, _) = ty { args.as_slice() } else { &[] };
            let aliased = apply(&alias.decl.ty, &substitution(&alias.decl.header.type_params, args), Some(&alias.scope));
            // an alias that cannot be read, such as a mapped type, stays the name it is
            return if aliased == TsType::Unknown { vec![ty.clone()] } else { self.expand(&aliased, depth + 1) };
        }
        let values: Vec<TsType> = sym.of(DeclKind::Enum).into_iter().flat_map(|located| located.decl.members.iter().map(|member| member.ty.clone())).collect();
        if values.is_empty() { vec![ty.clone()] } else { values }
    }

    /// Whether `ty` is, or holds, an enum.
    pub(super) fn has_enum(&self, ty: &TsType, depth: usize) -> bool {
        match ty {
            TsType::Union(members) => members.iter().any(|member| self.has_enum(member, depth + 1)),
            _ => sym_of_type(ty).filter(|_| depth < MAX_DEPTH).is_some_and(|sym| {
                !sym.of(DeclKind::Enum).is_empty()
                    || sym.of(DeclKind::Alias).first().is_some_and(|alias| self.has_enum(&apply(&alias.decl.ty, &Subst::new(), Some(&alias.scope)), depth + 1))
            }),
        }
    }

    pub(super) fn bases_of(&self, ty: &TsType) -> Vec<TsType> {
        sym_of_type(ty)
            .into_iter()
            .flat_map(|sym| sym.types().into_iter().flat_map(|located| bases(&located.decl, &located.scope)).collect::<Vec<_>>())
            .collect()
    }
}
