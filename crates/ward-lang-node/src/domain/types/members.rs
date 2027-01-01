//! The members of a type, as 0.12.x `Members`, `SymMembers` and `MemberValues` find them: through
//! the declarations a name resolves to, their aliases and heritage, and the global box of a
//! primitive.

use super::instantiate::{Subst, apply, apply_member};
use super::model::{DeclKind, Member, Sig, TsType};
use super::program::{NameRef, Program, Sym, member as namespace_member};
use std::sync::Arc;

const MAX_DEPTH: usize = 12;

/// A member found on a type: the member, its signatures, its type and the type that declares it.
#[derive(Clone)]
pub struct Found {
    pub member: Member,
    pub sigs: Vec<Sig>,
    pub ty: TsType,
    pub owner: String,
}

/// Finds the members of types over the declarations of a program.
pub struct Members {
    program: Arc<Program>,
    /// Whether `strictBindCallApply` is off for the file asked about.
    bind_gives_any: bool,
}

impl Members {
    pub fn new(program: Arc<Program>, bind_gives_any: bool) -> Self {
        Self { program, bind_gives_any }
    }

    pub fn global(&self, name: &str) -> Option<Sym> {
        self.program.global(name)
    }

    /// The member `name` of `receiver`.
    pub fn find(&self, receiver: &TsType, name: &str) -> Option<Found> {
        self.find_at(receiver, name, 0)
    }

    fn find_at(&self, receiver: &TsType, name: &str, depth: usize) -> Option<Found> {
        if depth > MAX_DEPTH {
            return None;
        }
        match receiver {
            TsType::Named(type_name, args, reference) => {
                let sym = match boxed(type_name) {
                    Some(boxed) => self.global(boxed),
                    None => reference.as_ref().and_then(|reference| reference.sym()),
                };
                sym.and_then(|sym| self.in_sym(Some(&sym), args, name, depth))
            }
            TsType::Obj(members) => members.iter().find(|member| member.name == name).map(|member| Found { member: member.clone(), sigs: member.sigs.clone(), ty: member.ty.clone(), owner: receiver.print() }),
            TsType::Union(parts) => self.union(parts, name, depth),
            TsType::Inter(parts) => parts.iter().find_map(|part| self.find_at(part, name, depth + 1)),
            TsType::Typeof(type_name, reference) => self.statics(type_name, reference.as_ref(), name, depth),
            TsType::Unknown => None,
            TsType::Arr(element) => self.in_sym(self.global("Array").as_ref(), std::slice::from_ref(element.as_ref()), name, depth),
            TsType::Tuple(elements) => self.in_sym(self.global("Array").as_ref(), &[common(elements)], name, depth),
            TsType::Fn(sig) => self.of_function(name, std::slice::from_ref(sig), depth),
        }
    }

    /// The member `name` that every function has. With `strictBindCallApply` off, `bind`, `call`
    /// and `apply` give the `any` of `Function`. With it on, or not known, their signatures are not
    /// modelled: what they give is unknown, unless `call` or `apply` is applied to a function whose
    /// signatures all return `any`.
    fn of_function(&self, name: &str, own: &[Sig], depth: usize) -> Option<Found> {
        let found = self.in_sym(self.global("Function").as_ref(), &[], name, depth)?;
        let gives_any = !own.is_empty() && own.iter().all(|sig| sig.returns.name() == Some("any"));
        if self.bind_gives_any || !binds(name) || (name != "bind" && gives_any) {
            return Some(found);
        }
        let unread = |sig: Sig| Sig { returns: TsType::Unknown, ..sig };
        let ty = match found.ty {
            TsType::Fn(sig) => TsType::Fn(Box::new(unread(*sig))),
            _ => TsType::Unknown,
        };
        Some(Found { sigs: found.sigs.into_iter().map(unread).collect(), ty, ..found })
    }

    fn union(&self, parts: &[TsType], name: &str, depth: usize) -> Option<Found> {
        let mut founds = Vec::new();
        for part in parts.iter().filter(|part| !is_nullish(part)) {
            let found = self.find_at(part, name, depth + 1).filter(|found| found.ty.is_known())?;
            founds.push(found);
        }
        if founds.is_empty() {
            return None;
        }
        let mut types: Vec<TsType> = Vec::new();
        for found in &founds {
            if !types.iter().any(|seen| seen.print() == found.ty.print()) {
                types.push(found.ty.clone());
            }
        }
        let first = founds.swap_remove(0);
        let single = types.len() == 1;
        Some(Found { member: first.member, sigs: if single { first.sigs } else { Vec::new() }, ty: if single { types.remove(0) } else { TsType::Union(types) }, owner: first.owner })
    }

    fn in_sym(&self, sym: Option<&Sym>, args: &[TsType], name: &str, depth: usize) -> Option<Found> {
        let sym = sym?;
        let mut own: Vec<Member> = Vec::new();
        let mut sigs = Vec::new();
        let mut owner = String::new();
        for located in sym.types() {
            let decl = &located.decl;
            let subst = substitution(&decl.header.type_params, args);
            if decl.kind == DeclKind::Alias {
                if let Some(via_alias) = self.find_at(&apply(&decl.ty, &subst, Some(&located.scope)), name, depth + 1) {
                    return Some(via_alias);
                }
                continue;
            }
            let found: Vec<Member> = decl.members.iter().filter(|member| member.name == name && !member.has(Member::STATIC)).map(|member| apply_member(member, &subst, Some(&located.scope))).collect();
            if owner.is_empty() && !found.is_empty() {
                owner.clone_from(&decl.name);
            }
            sigs.extend(found.iter().flat_map(|member| member.sigs.iter().cloned()));
            own.extend(found);
        }
        if own.is_empty() {
            return self.heritage(sym, args, name, depth);
        }
        let first = own.swap_remove(0);
        let ty = first.ty.clone();
        Some(Found { member: first, sigs, ty, owner })
    }

    fn heritage(&self, sym: &Sym, args: &[TsType], name: &str, depth: usize) -> Option<Found> {
        for located in sym.types() {
            let subst = substitution(&located.decl.header.type_params, args);
            for base in &located.decl.header.extends_types {
                if let Some(found) = self.find_at(&apply(base, &subst, Some(&located.scope)), name, depth + 1) {
                    return Some(found);
                }
            }
        }
        None
    }

    fn statics(&self, type_name: &str, reference: Option<&Arc<NameRef>>, name: &str, depth: usize) -> Option<Found> {
        let sym = reference.and_then(|reference| reference.sym())?;
        if name == "prototype" && !sym.of(DeclKind::Class).is_empty() {
            return Some(prototype(type_name, reference, &sym));
        }
        for located in &sym.parts {
            let decl = &located.decl;
            for member in &decl.members {
                if (decl.kind == DeclKind::Enum || member.has(Member::STATIC)) && member.name == name {
                    let applied = apply_member(member, &Subst::new(), Some(&located.scope));
                    return Some(Found { sigs: applied.sigs.clone(), ty: applied.ty.clone(), member: applied, owner: decl.name.clone() });
                }
            }
        }
        if let Some(namespaced) = namespace_member(&sym, name) {
            let value = value_of(Some(&namespaced), name);
            return Some(Found { member: Member::new(name, value.clone(), Vec::new(), 0, Vec::new()), sigs: Vec::new(), ty: value, owner: type_name.to_owned() });
        }
        // a declared function has the members of `Function` too; only those the option makes `any` are read
        let function = !sym.of(DeclKind::Class).is_empty() || (self.bind_gives_any && binds(name) && !sym.of(DeclKind::Function).is_empty());
        if !function {
            return None;
        }
        let base = sym.of(DeclKind::Class).into_iter().find_map(|located| located.decl.header.extends_types.first().map(|base| apply(base, &Subst::new(), Some(&located.scope))));
        match base {
            Some(base) if self.bind_gives_any && binds(name) => self.inherited_static(&base, name, depth),
            _ => self.of_function(name, &[], depth + 1),
        }
    }

    /// `bind`, `call` or `apply` of a class that extends `base`, which may have a static of that name
    /// itself or from its own base. Unknown when `base` is not a named type that is read.
    fn inherited_static(&self, base: &TsType, name: &str, depth: usize) -> Option<Found> {
        let TsType::Named(base_name, _, reference) = base else { return None };
        self.find_at(&TsType::Typeof(base_name.clone(), reference.clone()), name, depth + 1)
    }
}

/// Whether `strictBindCallApply` decides what the member `name` of a function gives.
fn binds(name: &str) -> bool {
    matches!(name, "bind" | "call" | "apply")
}

/// The one type all of `types` print as, unknown when they differ.
pub fn common(types: &[TsType]) -> TsType {
    match types.first() {
        Some(first) if types.iter().all(|ty| ty.print() == first.print()) => first.clone(),
        _ => TsType::Unknown,
    }
}

/// The global interface that boxes the primitive `name`.
pub fn boxed(name: &str) -> Option<&'static str> {
    let first = name.chars().next()?;
    if name == "string" || first == '"' {
        return Some("String");
    }
    if name == "number" || super::literals::starts_number(name) || first == '-' {
        return Some("Number");
    }
    match name {
        "boolean" | "true" | "false" => Some("Boolean"),
        "bigint" => Some("BigInt"),
        "symbol" => Some("Symbol"),
        _ => None,
    }
}

/// The `prototype` of a class is the class itself, with `any` for each of its type parameters, and
/// not the `any` that every function has by that name.
fn prototype(type_name: &str, reference: Option<&Arc<NameRef>>, sym: &Sym) -> Found {
    let arity = sym.of(DeclKind::Class).iter().map(|located| located.decl.header.type_params.len()).max().unwrap_or(0);
    let ty = TsType::Named(type_name.to_owned(), vec![TsType::named("any"); arity], reference.cloned());
    Found { member: Member::new("prototype", ty.clone(), Vec::new(), 0, Vec::new()), sigs: Vec::new(), ty, owner: type_name.to_owned() }
}

/// Whether `ty` is `null` or `undefined`.
pub fn is_nullish(ty: &TsType) -> bool {
    matches!(ty, TsType::Named(name, args, _) if args.is_empty() && (name == "null" || name == "undefined"))
}

/// The substitution of `params` by `args`, unknown for a missing one.
pub fn substitution(params: &[String], args: &[TsType]) -> Subst {
    params.iter().enumerate().map(|(index, param)| (param.clone(), args.get(index).cloned().unwrap_or(TsType::Unknown))).collect()
}

/// The type of the value that `sym` declares as `name`: the type of its variable, or `typeof name`.
pub fn value_of(sym: Option<&Sym>, name: &str) -> TsType {
    let Some(sym) = sym else {
        return TsType::Unknown;
    };
    if let Some(located) = sym.of(DeclKind::Variable).first() {
        return apply(&located.decl.ty, &Subst::new(), Some(&located.scope));
    }
    if sym.parts.iter().any(|located| located.decl.is_value()) { TsType::Typeof(name.to_owned(), Some(Arc::new(NameRef::resolved(Some(sym.clone()), name)))) } else { TsType::Unknown }
}
