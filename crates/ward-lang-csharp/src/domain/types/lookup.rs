//! Member lookup on resolved types: the types a type is, with the arguments its bases are
//! instantiated with; the methods a name can mean; and the one overload a call picks. An overload
//! is picked only when it is the sole one that can apply, or the sole one whose parameters are
//! exactly the types of the arguments; every other call is left unknown.

use super::members::target;
use super::model::{Decl, Library, Member, MemberKind, Part, Using, key};
use super::resolve::{Index, Typed, Where, named};
use ward_analysis_api::domain::types::{CallTarget, ParameterModifier, TypeKind, TypeRef};

const LIMIT: usize = 64;

/// What one argument of a call is known to be.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Arg {
    Known(Typed),
    /// A lambda with this many parameters.
    Lambda(usize),
    /// An integer literal.
    Int,
    Unknown,
}

/// How well an argument goes with a parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Fit {
    No,
    Maybe,
    Yes,
}

/// A method a name can mean, with the types its declaring type's parameters stand for.
pub(super) struct Cand<'a> {
    pub key: &'a str,
    pub decl: &'a Decl,
    pub part: &'a Part,
    pub member: &'a Member,
    pub bindings: Vec<(String, Typed)>,
}

/// What the candidates make of a call.
pub(super) enum Pick {
    /// No candidate can apply.
    Absent,
    /// Some can, and none is the one; the type all the candidates return, when it is one.
    Unsure(Option<Typed>),
    Found(Box<Resolved>),
}

/// The method a call resolves to and the type it returns.
#[derive(Clone)]
pub(super) struct Resolved {
    pub target: CallTarget,
    pub returns: Option<Typed>,
}

struct Applied {
    fit: Fit,
    /// Whether every parameter is exactly the type of its argument, in the normal form.
    exact: bool,
    binds: Vec<(String, Typed)>,
}

impl Index {
    /// The type of a type reference, with its declaration when the table or the project has it.
    pub fn typed_of(&self, ty: &TypeRef) -> Typed {
        let decl = (ty.array_depth == 0).then(|| key(&ty.name, ty.arguments.len())).filter(|k| self.types.contains_key(k));
        Typed { ty: ty.clone(), decl }
    }

    /// The type and every type it is: its bases with their arguments, then what every class,
    /// struct and enum is. None when a base is not known.
    pub fn chain(&self, start: &Typed) -> Option<Vec<Typed>> {
        let ident = format!("{:?}|{:?}", start.decl, start.ty.arguments);
        if let Some(known) = self.chains.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(&ident) {
            return known.clone();
        }
        let built = self.build_chain(start);
        self.chains.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(ident, built.clone());
        built
    }

    fn build_chain(&self, start: &Typed) -> Option<Vec<Typed>> {
        start.decl.as_ref()?;
        let mut found = vec![start.clone()];
        let mut next = 0;
        while next < found.len() {
            let current = found[next].clone();
            next += 1;
            for base in self.instantiated_bases(&current)? {
                if !found.contains(&base) {
                    found.push(base);
                }
            }
            if found.len() > LIMIT {
                return None;
            }
        }
        let kinds: Vec<TypeKind> = found.iter().filter_map(|t| t.decl.as_ref().and_then(|k| self.types.get(k))).map(|d| d.kind).collect();
        for (kind, root) in [(TypeKind::Struct, "System.ValueType"), (TypeKind::Enum, "System.Enum"), (TypeKind::Class, "System.Object")] {
            let wanted = kind == TypeKind::Class || kinds.contains(&kind);
            let root = self.typed_of(&named(root));
            if wanted && root.decl.is_some() && !found.contains(&root) {
                found.push(root);
            }
        }
        Some(found)
    }

    /// The direct bases of `typed`, as its arguments instantiate them.
    fn instantiated_bases(&self, typed: &Typed) -> Option<Vec<Typed>> {
        let decl = self.types.get(typed.decl.as_ref()?)?;
        let mut bases = Vec::new();
        for part in &decl.parts {
            let bindings = self.part_bindings(decl, part, typed)?;
            let at = Where { levels: &part.levels, outer: &part.outer, own: None, type_params: &part.type_params, method_params: &[] };
            for base in &part.bases {
                let resolved = self.resolve_with(base.as_ref()?, &at, &bindings)?;
                resolved.decl.as_ref()?;
                bases.push(resolved);
            }
        }
        Some(bases)
    }

    /// The types the type parameters of a part stand for in `typed`; none for a nested type of a
    /// generic type.
    fn part_bindings(&self, decl: &Decl, part: &Part, typed: &Typed) -> Option<Vec<(String, Typed)>> {
        if part.type_params.len() != decl.arity || typed.ty.arguments.len() != decl.arity {
            return None;
        }
        Some(part.type_params.iter().zip(&typed.ty.arguments).map(|(name, arg)| (name.clone(), self.typed_of(arg))).collect())
    }

    /// The type of the field or property `name` of the type or of one it inherits from; through a
    /// type name (`static_only`) it is a static one, a constant or an enum member.
    pub fn member_of(&self, owner: &Typed, name: &str, static_only: bool) -> Option<Typed> {
        for entry in self.chain(owner)? {
            let decl_key = entry.decl.as_deref()?;
            let decl = self.types.get(decl_key)?;
            for part in &decl.parts {
                let Some(member) = part.members.iter().find(|m| m.name == name && matches!(m.kind, MemberKind::Field | MemberKind::Property)) else { continue };
                if static_only && !member.mods.contains("static") {
                    return None;
                }
                let bindings = self.part_bindings(decl, part, &entry)?;
                let at = Where { levels: &part.levels, outer: &part.outer, own: Some(decl_key), type_params: &part.type_params, method_params: &[] };
                return self.resolve_with(member.ty.as_ref()?, &at, &bindings);
            }
        }
        None
    }

    /// Whether a project type in the chain of `owner` declares the collection `name` or the lookup
    /// that goes with it: `ContainsKey` for `Keys`, `ContainsValue` for `Values`.
    pub fn redefines_lookup(&self, owner: &Typed, name: &str) -> bool {
        let lookup = match name {
            "Keys" => "ContainsKey",
            "Values" => "ContainsValue",
            _ => return false,
        };
        let declares = |decl: &Decl| decl.library == Library::Project && decl.parts.iter().any(|part| part.members.iter().any(|m| m.name == name || m.name == lookup));
        self.chain(owner).into_iter().flatten().any(|entry| entry.decl.as_deref().and_then(|key| self.types.get(key)).is_some_and(declares))
    }

    /// The namespaces a file looks names up in: those it is inside, their parents and the usings.
    pub fn scope(&self, levels: &[super::model::Level]) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        for level in levels {
            let mut namespace = level.namespace.as_str();
            while !namespace.is_empty() {
                found.push(namespace.to_owned());
                namespace = namespace.rsplit_once('.').map_or("", |(parent, _)| parent);
            }
            found.extend(level.usings.iter().filter_map(|using| match using {
                Using::Namespace(ns) => Some(ns.clone()),
                _ => None,
            }));
        }
        found.extend(self.global_usings().iter().filter_map(|using| if let Using::Namespace(ns) = using { Some(ns.clone()) } else { None }));
        found.sort();
        found.dedup();
        found
    }

    fn chain_settled(&self, chain: &[Typed]) -> bool {
        chain.iter().all(|entry| entry.decl.as_deref().is_some_and(|k| self.settled_decl(k)))
    }

    /// Whether no conversion to or from the type is hidden: it is the project's with no
    /// conversion operator, or a type of the table that is not marked open.
    fn settled_decl(&self, decl_key: &str) -> bool {
        self.types.get(decl_key).is_some_and(|decl| match decl.library {
            Library::Project => !decl.has_unresolved_base() && decl.parts.iter().all(|part| !part.converts),
            Library::Complete => true,
            Library::Partial => !decl.mods.contains("open"),
        })
    }
}

/// The operators of a project type.
impl Index {
    /// The class or struct that declares the `==` a comparison of a value of the type `key` calls:
    /// the type itself or the nearest base class the project declares. A base that is not the
    /// project's is not looked at.
    pub fn equality_operator(&self, key: &str) -> Option<TypeRef> {
        std::iter::once(key.to_owned())
            .chain(self.ancestors(key))
            .filter_map(|key| self.types.get(&key))
            .find(|decl| decl.kind != TypeKind::Interface && decl.parts.iter().any(|part| part.equates))
            .map(|decl| named(&decl.name))
    }
}

/// Looking methods up in a type chain.
impl Index {
    /// The methods called `name` in `chain`, nearest first, with those another one hides left out.
    /// A class or struct receiver is decided by its own members and its base classes' (an
    /// interface member it implements is not a competing overload); the interfaces are looked at
    /// only for an interface receiver, or when the classes have no method of that name (a default
    /// interface method). None when a field or property of that name could be called instead.
    pub fn methods_named<'a>(&'a self, chain: &[Typed], name: &str) -> Option<Vec<Cand<'a>>> {
        let interface_receiver = chain.first().and_then(|t| t.decl.as_ref()).and_then(|k| self.types.get(k)).is_some_and(|d| d.kind == TypeKind::Interface);
        if !interface_receiver {
            let own = self.collect_methods(chain, name, true)?;
            if !own.is_empty() {
                return Some(self.without_hidden(own));
            }
        }
        Some(self.without_hidden(self.collect_methods(chain, name, false)?))
    }

    fn collect_methods<'a>(&'a self, chain: &[Typed], name: &str, skip_interfaces: bool) -> Option<Vec<Cand<'a>>> {
        let mut found: Vec<Cand<'a>> = Vec::new();
        for (at, entry) in chain.iter().enumerate() {
            let (decl_key, decl) = entry.decl.as_deref().and_then(|k| self.types.get_key_value(k))?;
            if skip_interfaces && decl.kind == TypeKind::Interface {
                continue;
            }
            for part in &decl.parts {
                let bindings = self.part_bindings(decl, part, entry)?;
                for member in part.members.iter().filter(|m| m.name == name) {
                    match member.kind {
                        MemberKind::Field | MemberKind::Property if self.invocable(decl_key, part, member, &bindings) => return None,
                        MemberKind::Field | MemberKind::Property => {}
                        MemberKind::Method if at == 0 || !member.mods.contains("private") => {
                            found.push(Cand { key: decl_key, decl, part, member, bindings: bindings.clone() });
                        }
                        _ => {}
                    }
                }
            }
        }
        Some(found)
    }

    /// Whether a field or property can be called: its type is a delegate, or is not known.
    fn invocable(&self, decl_key: &str, part: &Part, member: &Member, bindings: &[(String, Typed)]) -> bool {
        let at = Where { levels: &part.levels, outer: &part.outer, own: Some(decl_key), type_params: &part.type_params, method_params: &[] };
        let typed = member.ty.as_ref().and_then(|written| self.resolve_with(written, &at, bindings));
        typed.is_none_or(|typed| match typed.decl.as_ref().and_then(|k| self.types.get(k)) {
            Some(decl) => decl.kind == TypeKind::Delegate,
            None => !(typed.ty.primitive || typed.ty.array_depth > 0),
        })
    }

    /// The candidates of `found` whose parameters differ from every nearer one.
    fn without_hidden<'a>(&self, found: Vec<Cand<'a>>) -> Vec<Cand<'a>> {
        let mut kept: Vec<(Option<Vec<Typed>>, Cand<'a>)> = Vec::new();
        for cand in found {
            let signature = self.parameters(&cand);
            if signature.is_some() && kept.iter().any(|(other, _)| other == &signature) {
                continue;
            }
            kept.push((signature, cand));
        }
        kept.into_iter().map(|entry| entry.1).collect()
    }

    /// The parameter types of a candidate, its method type parameters standing for themselves.
    fn parameters(&self, cand: &Cand<'_>) -> Option<Vec<Typed>> {
        self.parameter_slots(cand).into_iter().collect()
    }

    /// Each parameter type of a candidate, none for one that cannot be resolved.
    fn parameter_slots(&self, cand: &Cand<'_>) -> Vec<Option<Typed>> {
        let mut bindings = cand.bindings.clone();
        bindings.extend(cand.member.type_params.iter().map(|name| (name.clone(), Typed { ty: named(name), decl: None })));
        let at = Where { levels: &cand.part.levels, outer: &cand.part.outer, own: Some(cand.key), type_params: &cand.part.type_params, method_params: &cand.member.type_params };
        cand.member.params.iter().map(|param| param.ty.as_ref().and_then(|written| self.resolve_with(written, &at, &bindings))).collect()
    }

    /// The extension methods called `name` that the namespaces `scope` bring in. None when a
    /// namespace in scope is one the project and the table do not know, which may hold more.
    pub fn extension_methods<'a>(&'a self, scope: &[String], name: &str) -> Option<Vec<Cand<'a>>> {
        if scope.iter().any(|ns| !self.is_namespace(ns)) {
            return None;
        }
        let mut found = Vec::new();
        for (decl_key, decl) in self.extensions.iter().filter_map(|k| self.types.get_key_value(k)) {
            let namespace = decl.name.rsplit_once('.').map_or("", |(ns, _)| ns);
            if decl.kind != TypeKind::Class || decl.arity != 0 || !decl.mods.contains("static") || !scope.contains(&namespace.to_owned()) || !self.is_namespace(namespace) {
                continue;
            }
            for part in &decl.parts {
                for member in part.members.iter().filter(|m| m.name == name && m.kind == MemberKind::Method && m.params.first().is_some_and(|p| p.is_this)) {
                    found.push(Cand { key: decl_key, decl, part, member, bindings: Vec::new() });
                }
            }
        }
        Some(found)
    }
}

/// Choosing an overload and converting arguments to parameters.
impl Index {
    /// The call a name with these arguments is, among `cands`, when exactly one can be.
    pub fn pick(&self, cands: &[Cand<'_>], args: &[Arg], extension: Option<&Typed>) -> Pick {
        let in_library = cands.iter().filter(|c| c.decl.library != Library::Project).count();
        // Without a framework the table cannot say which overloads exist; after .NET 8 more may.
        let unsure = in_library > 1 && !self.framework().overloads_settled() || in_library > 0 && self.framework().min.is_none();
        if unsure {
            return if cands.is_empty() { Pick::Absent } else { Pick::Unsure(self.common_return(cands)) };
        }
        let mut all: Vec<Arg> = extension.map(|receiver| Arg::Known(receiver.clone())).into_iter().collect();
        all.extend_from_slice(args);
        let possible: Vec<(&Cand<'_>, Applied)> = cands.iter().map(|cand| (cand, self.apply(cand, &all))).filter(|(_, applied)| applied.fit != Fit::No).collect();
        let chosen = match possible.as_slice() {
            [] => return Pick::Absent,
            [only] if only.1.fit == Fit::Yes => only,
            _ => {
                let mut exact = possible.iter().filter(|(_, applied)| applied.exact);
                match (exact.next(), exact.next()) {
                    (Some(first), None) => first,
                    _ => return Pick::Unsure(self.common_return(cands)),
                }
            }
        };
        if chosen.0.member.mods.contains(super::bcl::VARIES) {
            return Pick::Unsure(self.common_return(cands));
        }
        self.resolved(chosen.0, &chosen.1.binds).map_or_else(|| Pick::Unsure(self.common_return(cands)), |found| Pick::Found(Box::new(found)))
    }
}

/// What the candidates of a call agree on, when none is picked.
impl Index {
    /// The one type every candidate returns: whichever the call binds to.
    fn common_return(&self, cands: &[Cand<'_>]) -> Option<Typed> {
        let mut returns = cands.iter().map(|cand| {
            let member = cand.member;
            let at = Where { levels: &cand.part.levels, outer: &cand.part.outer, own: Some(cand.key), type_params: &cand.part.type_params, method_params: &member.type_params };
            let written = member.ty.as_ref()?;
            // A return type that depends on the method's own type parameters is not one type.
            if written.last_name().is_some_and(|name| member.type_params.iter().any(|p| p == name)) {
                return None;
            }
            self.resolve_with(written, &at, &cand.bindings)
        });
        let first = returns.next()??;
        returns.all(|other| other.as_ref() == Some(&first)).then_some(first)
    }

    /// The type of the `out` parameter at `position` of the methods `cands` with `arity` parameters,
    /// when they agree.
    pub fn out_type(&self, cands: &[Cand<'_>], arity: usize, position: usize) -> Option<Typed> {
        let mut types = cands.iter().filter(|cand| cand.member.params.len() == arity).filter_map(|cand| {
            let param = cand.member.params.get(position).filter(|p| p.modifier == Some(ParameterModifier::Out))?;
            let at = Where { levels: &cand.part.levels, outer: &cand.part.outer, own: Some(cand.key), type_params: &cand.part.type_params, method_params: &cand.member.type_params };
            Some(param.ty.as_ref().and_then(|written| self.resolve_with(written, &at, &cand.bindings)))
        });
        let first = types.next()??;
        types.all(|other| other.as_ref() == Some(&first)).then_some(first)
    }

    fn resolved(&self, cand: &Cand<'_>, binds: &[(String, Typed)]) -> Option<Resolved> {
        let target = target(self, cand.key, cand.decl, cand.part, cand.member)?;
        let mut bindings = cand.bindings.clone();
        bindings.extend_from_slice(binds);
        let at = Where { levels: &cand.part.levels, outer: &cand.part.outer, own: Some(cand.key), type_params: &cand.part.type_params, method_params: &cand.member.type_params };
        let returns = cand.member.ty.as_ref().and_then(|written| self.resolve_with(written, &at, &bindings));
        Some(Resolved { target, returns })
    }

    fn apply(&self, cand: &Cand<'_>, args: &[Arg]) -> Applied {
        let none = Applied { fit: Fit::No, exact: false, binds: Vec::new() };
        let member = cand.member;
        let passed_by_reference = member.params.iter().any(|p| matches!(p.modifier, Some(ParameterModifier::Ref | ParameterModifier::Out)));
        let variadic = member.params.last().is_some_and(|p| p.modifier == Some(ParameterModifier::Params));
        let required = member.params.iter().filter(|p| !p.optional && p.modifier != Some(ParameterModifier::Params)).count();
        // The arity rules an overload out before its parameter types are read: one of another arity
        // is not a rival even when a type of its parameters is unknown.
        if passed_by_reference || args.len() < required || (args.len() > member.params.len() && !variadic) {
            return none;
        }
        let params = self.parameter_slots(cand);
        let normal = args.len() == params.len() && !variadic;
        let mut applied = Applied { fit: Fit::Yes, exact: normal && member.type_params.is_empty(), binds: Vec::new() };
        for (at, arg) in args.iter().enumerate() {
            let method_params = &member.type_params;
            let fit = match params.get(at) {
                Some(Some(param)) if variadic && at == params.len() - 1 => self.fit(param, arg, method_params, &mut applied.binds).max(self.fit_element(param, arg, method_params, &mut applied.binds)),
                Some(Some(param)) => self.fit(param, arg, method_params, &mut applied.binds),
                Some(None) => Fit::Maybe,
                None => match params.last() {
                    Some(Some(last)) => self.fit_element(last, arg, method_params, &mut applied.binds),
                    Some(None) => Fit::Maybe,
                    None => Fit::No,
                },
            };
            applied.exact &= matches!(arg, Arg::Known(known) if params.get(at).and_then(Option::as_ref).is_some_and(|param| param.ty == known.ty));
            applied.fit = applied.fit.min(fit);
            if fit == Fit::No {
                return none;
            }
        }
        applied
    }

    /// An argument against the element type of a `params` array.
    fn fit_element(&self, param: &Typed, arg: &Arg, method_params: &[String], binds: &mut Vec<(String, Typed)>) -> Fit {
        if param.ty.array_depth == 0 {
            return Fit::No;
        }
        let mut element = param.ty.clone();
        element.array_depth -= 1;
        self.fit(&self.typed_of(&element), arg, method_params, binds)
    }

    fn fit(&self, param: &Typed, arg: &Arg, method_params: &[String], binds: &mut Vec<(String, Typed)>) -> Fit {
        match arg {
            Arg::Unknown => Fit::Maybe,
            Arg::Lambda(count) => lambda_fit(&param.ty, *count),
            Arg::Int => int_fit(self, param, method_params, binds),
            Arg::Known(known) => self.convert(known, param, method_params, binds),
        }
    }

    fn convert(&self, arg: &Typed, param: &Typed, method_params: &[String], binds: &mut Vec<(String, Typed)>) -> Fit {
        if is_method_param(&param.ty, method_params) {
            return bind(binds, &param.ty.name, arg);
        }
        if arg.ty == param.ty {
            return Fit::Yes;
        }
        if param.ty.name == "System.Object" && param.ty.array_depth == 0 {
            return Fit::Yes;
        }
        let flat = arg.ty.array_depth == 0 && param.ty.array_depth == 0;
        if arg.ty.primitive && param.ty.primitive && flat {
            return widening(&arg.ty.name, &param.ty.name);
        }
        if flat && ((arg.ty.primitive && param.ty.name == "System.String") || (param.ty.primitive && arg.ty.name == "System.String")) {
            return Fit::No;
        }
        if arg.ty.array_depth > 0 || param.ty.array_depth > 0 {
            return self.convert_array(arg, param, method_params, binds);
        }
        let Some(chain) = self.chain(arg) else { return Fit::Maybe };
        let wanted = chain.iter().find(|entry| entry.ty.name == param.ty.name && entry.ty.arguments.len() == param.ty.arguments.len());
        match wanted {
            Some(entry) => self.convert_arguments(&entry.ty.arguments, &param.ty.arguments, method_params, binds),
            None if self.chain_settled(&chain) && param.decl.as_ref().is_some_and(|k| self.settled_decl(k)) && !arg.ty.primitive && !param.ty.primitive => Fit::No,
            None => Fit::Maybe,
        }
    }

    fn convert_arguments(&self, have: &[TypeRef], want: &[TypeRef], method_params: &[String], binds: &mut Vec<(String, Typed)>) -> Fit {
        let mut fit = Fit::Yes;
        for (given, wanted) in have.iter().zip(want) {
            let step = if is_method_param(wanted, method_params) {
                bind(binds, &wanted.name, &self.typed_of(given))
            } else if given == wanted {
                Fit::Yes
            } else if mentions(wanted, method_params) {
                self.convert(&self.typed_of(given), &self.typed_of(wanted), method_params, binds).min(Fit::Maybe)
            } else {
                Fit::Maybe
            };
            fit = fit.min(step);
        }
        fit
    }

    fn convert_array(&self, arg: &Typed, param: &Typed, method_params: &[String], binds: &mut Vec<(String, Typed)>) -> Fit {
        if arg.ty.array_depth == param.ty.array_depth {
            let (mut have, mut want) = (arg.ty.clone(), param.ty.clone());
            have.array_depth -= 1;
            want.array_depth -= 1;
            return self.convert(&self.typed_of(&have), &self.typed_of(&want), method_params, binds).min(Fit::Maybe);
        }
        let is_array_type = param.ty.name == "System.Array" && param.ty.array_depth == 0;
        if is_array_type {
            return Fit::Yes;
        }
        Fit::Maybe
    }

    /// Whether an implicit identity or reference conversion takes `from` to `to`: false only when
    /// both are known and every supertype of `from` is, none when that cannot be told. A value type,
    /// an array, a delegate, a nullable and a type parameter convert by other conversions, so they
    /// are not answered here except for the identity.
    pub fn reference_conversion(&self, from: &Typed, to: &Typed) -> Option<bool> {
        if from.ty == to.ty {
            return Some(true);
        }
        if from.ty.array_depth > 0 || to.ty.array_depth > 0 {
            return None;
        }
        let (from_decl, to_decl) = (self.types.get(from.decl.as_ref()?)?, self.types.get(to.decl.as_ref()?)?);
        if from.ty.primitive || from_decl.is_value_type() {
            return Some(false);
        }
        if to.ty.primitive || to_decl.is_value_type() {
            return Some(false);
        }
        if from_decl.kind == TypeKind::Delegate {
            return None;
        }
        let chain = self.chain(from)?;
        let same_definition = |entry: &&Typed| entry.ty.name == to.ty.name && entry.ty.arguments.len() == to.ty.arguments.len();
        match chain.iter().find(same_definition) {
            Some(entry) if entry.ty == to.ty => Some(true),
            Some(_) => None,
            None => self.chain_settled(&chain).then_some(false),
        }
    }
}

fn is_method_param(ty: &TypeRef, method_params: &[String]) -> bool {
    ty.array_depth == 0 && ty.arguments.is_empty() && method_params.contains(&ty.name)
}

fn mentions(ty: &TypeRef, method_params: &[String]) -> bool {
    method_params.contains(&ty.name) || ty.arguments.iter().any(|arg| mentions(arg, method_params))
}

/// Binds a method type parameter; a second, different binding makes the inference unknown.
fn bind(binds: &mut Vec<(String, Typed)>, name: &str, to: &Typed) -> Fit {
    match binds.iter().find(|(bound, _)| bound == name) {
        Some((_, existing)) if existing.ty != to.ty => Fit::Maybe,
        Some(_) => Fit::Yes,
        None => {
            binds.push((name.to_owned(), to.clone()));
            Fit::Yes
        }
    }
}

/// How many parameters the delegate type takes, when it is one of the library's.
fn delegate_inputs(ty: &TypeRef) -> Option<usize> {
    let count = ty.arguments.len();
    match ty.name.as_str() {
        "System.Func" => count.checked_sub(1),
        "System.Action" => Some(count),
        "System.Predicate" => Some(1),
        "System.Comparison" => Some(2),
        _ => None,
    }
}

fn lambda_fit(param: &TypeRef, count: usize) -> Fit {
    match delegate_inputs(param) {
        Some(inputs) if param.array_depth == 0 => if inputs == count { Fit::Yes } else { Fit::No },
        _ => Fit::Maybe,
    }
}

fn int_fit(index: &Index, param: &Typed, method_params: &[String], binds: &mut Vec<(String, Typed)>) -> Fit {
    if is_method_param(&param.ty, method_params) {
        return bind(binds, &param.ty.name, &index.typed_of(&TypeRef { name: "System.Int32".to_owned(), arguments: Vec::new(), array_depth: 0, primitive: true }));
    }
    if param.ty.array_depth > 0 {
        return Fit::No;
    }
    match param.ty.name.as_str() {
        "System.Int32" | "System.Int64" | "System.Single" | "System.Double" | "System.Decimal" | "System.Object" => Fit::Yes,
        "System.Byte" | "System.SByte" | "System.Int16" | "System.UInt16" | "System.UInt32" | "System.UInt64" => Fit::Maybe,
        "System.String" | "System.Boolean" | "System.Char" => Fit::No,
        _ => Fit::Maybe,
    }
}

/// The implicit numeric conversions between the primitive types.
fn widening(from: &str, to: &str) -> Fit {
    const TABLE: [(&str, &[&str]); 12] = [
        ("System.SByte", &["System.Int16", "System.Int32", "System.Int64", "System.Single", "System.Double", "System.Decimal"]),
        ("System.Byte", &["System.Int16", "System.UInt16", "System.Int32", "System.UInt32", "System.Int64", "System.UInt64", "System.Single", "System.Double", "System.Decimal"]),
        ("System.Int16", &["System.Int32", "System.Int64", "System.Single", "System.Double", "System.Decimal"]),
        ("System.UInt16", &["System.Int32", "System.UInt32", "System.Int64", "System.UInt64", "System.Single", "System.Double", "System.Decimal"]),
        ("System.Int32", &["System.Int64", "System.Single", "System.Double", "System.Decimal"]),
        ("System.UInt32", &["System.Int64", "System.UInt64", "System.Single", "System.Double", "System.Decimal"]),
        ("System.Int64", &["System.Single", "System.Double", "System.Decimal"]),
        ("System.UInt64", &["System.Single", "System.Double", "System.Decimal"]),
        ("System.Char", &["System.UInt16", "System.Int32", "System.UInt32", "System.Int64", "System.UInt64", "System.Single", "System.Double", "System.Decimal"]),
        ("System.Single", &["System.Double"]),
        ("System.Double", &[]),
        ("System.Decimal", &[]),
    ];
    match TABLE.iter().find(|(name, _)| *name == from) {
        Some((_, targets)) if targets.contains(&to) => Fit::Yes,
        Some(_) if TABLE.iter().any(|(name, _)| *name == to) || to == "System.Boolean" => Fit::No,
        _ => Fit::Maybe,
    }
}
