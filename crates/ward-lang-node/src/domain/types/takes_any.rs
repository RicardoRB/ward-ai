//! Whether a declared type takes an `any` value without losing anything: it is `any` or `unknown`,
//! by its own name, through an alias or as a member of a union. A type whose name resolves to no
//! declaration cannot be judged.

use super::instantiate::apply;
use super::literals::starts_number;
use super::members::substitution;
use super::model::{Decl, DeclKind, PRIMITIVES, TsType};
use super::program::NameRef;
use super::refs::sym_of_type;
use super::typer::awaited;
use super::unit::UnitModel;

/// How deep aliases and unions are read.
const MAX_DEPTH: usize = 12;

/// The type names that are known to be what they say without a declaration.
const BUILT_IN_NAMES: [&str; 7] = ["any", "unknown", "never", "object", "true", "false", "this"];

/// The containers of the standard library whose second type argument is what a generator returns.
const ITERATORS: [&str; 7] = ["Generator", "AsyncGenerator", "Iterator", "Iterable", "IterableIterator", "AsyncIterable", "AsyncIterableIterator"];

const PROMISES: [&str; 2] = ["Promise", "PromiseLike"];

/// The place of the returned value among the type arguments of a generator.
const RETURNED: usize = 1;

/// The answer to whether a type takes `any`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Takes {
    Yes,
    No,
    /// A name of the type is not resolved.
    Unknown,
}

impl Takes {
    /// The answer for a choice of types: one that takes `any` is enough, else a doubt stays.
    #[must_use]
    pub fn either(self, other: Self) -> Self {
        match (self, other) {
            (Self::Yes, _) | (_, Self::Yes) => Self::Yes,
            (Self::Unknown, _) | (_, Self::Unknown) => Self::Unknown,
            _ => Self::No,
        }
    }
}

/// How the returned value of a function reaches its declared result.
#[derive(Clone, Copy, Default)]
pub struct Returning {
    pub is_async: bool,
    pub is_generator: bool,
}

/// Reads declared types as one unit sees them.
pub struct Judge<'u> {
    pub unit: &'u UnitModel<'u>,
    /// The type parameters in force, which stand for a type and are none of the declared names.
    pub generics: Vec<String>,
}

impl Judge<'_> {
    /// Whether a value declared as `ty` takes `any`.
    pub fn takes(&self, ty: &TsType) -> Takes {
        self.members(ty, 0).iter().fold(Takes::No, |known, member| known.either(plain(member)))
    }

    /// Whether the value a function returns may be `any`, when it declares that it gives `result`.
    pub fn returned(&self, result: &TsType, shape: Returning) -> Takes {
        self.members(result, 0).iter().fold(Takes::No, |known, member| known.either(self.returned_to(member, shape)))
    }

    fn returned_to(&self, member: &TsType, shape: Returning) -> Takes {
        let TsType::Named(name, args, _) = member else { return plain(member) };
        if shape.is_generator && ITERATORS.contains(&name.as_str()) && !self.declares(name) {
            // the standard library defaults the returned type to `any`
            return args.get(RETURNED).map_or(Takes::Yes, |returned| self.takes(returned));
        }
        if shape.is_async && !shape.is_generator && PROMISES.contains(&name.as_str()) && !self.declares(name) {
            return args.first().map_or(Takes::Yes, |value| self.takes(&awaited(value.clone())));
        }
        plain(member)
    }

    /// Whether the unit binds `name` itself, so that it is not the one of the standard library.
    fn declares(&self, name: &str) -> bool {
        self.unit.module.binds(name)
    }

    /// Whether the members and signatures of `member` are not known: its name is not resolved, or
    /// it is, or intersects, an alias whose type is not read.
    pub fn is_unread(member: &TsType) -> bool {
        match member {
            TsType::Unknown => true,
            TsType::Inter(parts) => parts.iter().any(Self::is_unread),
            _ => sym_of_type(member).is_some_and(|sym| sym.of(DeclKind::Alias).iter().any(|alias| alias.decl.has(Decl::NOT_ANY))),
        }
    }

    /// The members of `ty`, read through unions and aliases; a member that cannot be read is
    /// unknown.
    pub fn members(&self, ty: &TsType, depth: usize) -> Vec<TsType> {
        if depth > MAX_DEPTH {
            return vec![TsType::Unknown];
        }
        match ty {
            TsType::Union(parts) => parts.iter().flat_map(|part| self.members(part, depth + 1)).collect(),
            TsType::Inter(parts) => vec![self.intersection(ty, parts, depth)],
            TsType::Named(name, args, reference) => self.named(ty, (name, args), reference.as_deref(), depth),
            TsType::Typeof(..) | TsType::Unknown => vec![TsType::Unknown],
            TsType::Arr(_) | TsType::Tuple(_) | TsType::Fn(_) | TsType::Obj(_) => vec![ty.clone()],
        }
    }

    /// `any` absorbs an intersection; another one is what it is, when its parts can be read.
    fn intersection(&self, whole: &TsType, parts: &[TsType], depth: usize) -> TsType {
        let members: Vec<TsType> = parts.iter().flat_map(|part| self.members(part, depth + 1)).collect();
        if let Some(any) = members.iter().find(|member| member.name() == Some("any")) {
            return any.clone();
        }
        if members.contains(&TsType::Unknown) { TsType::Unknown } else { whole.clone() }
    }

    fn named(&self, ty: &TsType, (name, args): (&str, &[TsType]), reference: Option<&NameRef>, depth: usize) -> Vec<TsType> {
        let standard = (PROMISES.contains(&name) || ITERATORS.contains(&name)) && !self.declares(name);
        if standard || is_built_in(name) || self.generics.iter().any(|generic| generic == name) {
            return vec![ty.clone()];
        }
        let Some(reference) = reference else { return vec![TsType::Unknown] };
        let Some(sym) = reference.sym() else {
            // a class or an interface of a function body is in no module scope
            let declared = reference.is_declared() || self.unit.declares_object_type(name);
            return vec![if declared { ty.clone() } else { TsType::Unknown }];
        };
        let Some(alias) = sym.of(DeclKind::Alias).first().copied() else { return vec![ty.clone()] };
        if alias.decl.has(Decl::NOT_ANY) {
            return vec![ty.clone()];
        }
        let substituted = substitution(&alias.decl.header.type_params, args);
        self.members(&apply(&alias.decl.ty, &substituted, Some(&alias.scope)), depth + 1)
    }
}

/// Whether a member is `any` or `unknown` itself.
fn plain(member: &TsType) -> Takes {
    match member {
        TsType::Unknown => Takes::Unknown,
        _ if matches!(member.name(), Some("any" | "unknown")) => Takes::Yes,
        _ => Takes::No,
    }
}

/// Whether `name` is a primitive, a keyword type or a literal.
fn is_built_in(name: &str) -> bool {
    BUILT_IN_NAMES.contains(&name)
        || PRIMITIVES.contains(&name)
        || name.starts_with(['"', '\'', '`', '-'])
        || starts_number(name)
}
