//! The signature a call or a `new` picks, as 0.12.x `CallTyper`, `ConstructTyper`,
//! `ArgumentTyper`, `Calls`, `Callables` and `ParamContext` choose it.

use super::Typer;
use super::chains::Stops;
use crate::domain::types::exprs::{self, SINGLE, member_name, name_of};
use crate::domain::types::instantiate::{Subst, apply, apply_sig};
use crate::domain::types::literals::widen;
use crate::domain::types::members::{is_nullish, substitution};
use crate::domain::types::model::{Decl, DeclKind, Member, Param, Sig, TsType};
use crate::domain::types::operators::{join, non_null};
use crate::domain::types::parse::parse;
use crate::domain::types::program::Sym;
use crate::domain::types::refs::sym_of_type;
use crate::domain::types::tree::{child, children, find, leaves, parts};
use crate::domain::types::unit::id;
use ward_analysis_api::domain::ir::SyntaxNode;

/// A resolved call: the type that owns it, its name, the signature picked and what it returns.
#[derive(Clone)]
pub struct Call {
    pub owner: String,
    pub name: String,
    pub sig: Sig,
    pub returns: TsType,
    pub is_static: bool,
}

/// Whether `found` are the parts of a call.
pub(super) fn is_call(found: &[&SyntaxNode]) -> bool {
    found.len() == 2 && found[1].kind == "arguments"
}

impl<'t> Typer<'t> {
    /// The call that `node` makes.
    pub fn call(&self, node: &'t SyntaxNode) -> Option<Call> {
        if let Some(known) = self.calls.borrow().get(&id(node)) {
            return known.clone();
        }
        self.calls.borrow_mut().insert(id(node), None);
        let resolved = self.resolve_call(node);
        self.calls.borrow_mut().insert(id(node), resolved.clone());
        resolved
    }

    fn resolve_call(&self, node: &'t SyntaxNode) -> Option<Call> {
        let found = parts(node);
        let callee = found[0];
        let types = self.argument_types(&exprs::arguments(found[1]), &self.context_sigs(callee));
        let callee_parts = parts(callee);
        let call = match (name_of(callee), member_name(&callee_parts)) {
            (None, Some(name)) => self.via_member(&callee_parts, name, &types),
            (None, None) => via_type(&self.type_of(callee), &types),
            (Some(target), _) => self.via_name(target, &types),
        }?;
        // `a?.b()` is `undefined` when `a` is missing
        let returns = match self.stops(&found) {
            Stops::May if call.returns.is_known() => join(call.returns, TsType::named("undefined")),
            Stops::Unsure => TsType::Unknown,
            _ => call.returns,
        };
        Some(Call { returns, ..call })
    }

    fn via_member(&self, found: &[&'t SyntaxNode], name: String, args: &[TsType]) -> Option<Call> {
        let receiver = non_null(self.type_of(found[0]));
        let member = self.find_member(&receiver, &name)?;
        let sigs = if member.sigs.is_empty() { callable(&member.ty) } else { member.sigs };
        let is_static = matches!(receiver, TsType::Typeof(..));
        pick(&sigs, args).map(|(sig, returns)| Call { owner: member.owner, name, sig, returns, is_static })
    }

    fn via_name(&self, name: &'t SyntaxNode, args: &[TsType]) -> Option<Call> {
        let call = via_type(&self.type_of(name), args)?;
        // a declared type that stays unknown is a doubt between overloads, not a type to infer
        if call.returns.is_known() || call.sig.returns.is_known() {
            return Some(call);
        }
        let inferred = self.return_of(self.declaration(name));
        Some(Call { returns: inferred, is_static: true, ..call })
    }

    pub(super) fn declaration(&self, name: &SyntaxNode) -> Option<&'t SyntaxNode> {
        let binding = self.model.reference(&name.span)?.resolved.as_ref()?;
        self.model.site(&binding.declaration).map(|site| site.node)
    }
}

/// Constructors and the arguments of calls.
impl<'t> Typer<'t> {
    /// The `new` that `node` makes.
    pub fn constructed(&self, node: &'t SyntaxNode) -> Option<Call> {
        if let Some(known) = self.constructs.borrow().get(&id(node)) {
            return known.clone();
        }
        self.constructs.borrow_mut().insert(id(node), None);
        let call = self.construct(node);
        self.constructs.borrow_mut().insert(id(node), call.clone());
        call
    }

    fn construct(&self, node: &'t SyntaxNode) -> Option<Call> {
        let found = parts(node);
        let target = *found.get(1)?;
        let name_node = constructed_name(target)?;
        let TsType::Typeof(type_name, Some(reference)) = self.type_of(name_node) else {
            return None;
        };
        let sym = reference.sym()?;
        let arguments = found.get(2).map(|arguments| exprs::arguments(arguments)).unwrap_or_default();
        let args = self.argument_types(&arguments, &[]);
        let instance = TsType::Named(type_name.clone(), self.type_arguments(&parts(target)), Some(reference));
        let declared = pick(&constructors(&sym), &args).map_or_else(|| Sig { type_params: Vec::new(), params: Vec::new(), returns: instance.clone(), guard: None }, |(sig, _)| sig);
        // the parameters of a constructor may name a type parameter of its class
        let mut type_params = declared.type_params;
        type_params.extend(sym.of(DeclKind::Class).into_iter().flat_map(|located| located.decl.header.type_params.iter().cloned()));
        let chosen = Sig { type_params, params: declared.params, returns: instance.clone(), guard: None };
        Some(Call { owner: type_name, name: "<init>".to_owned(), sig: chosen, returns: instance, is_static: false })
    }

    fn type_arguments(&self, target_parts: &[&SyntaxNode]) -> Vec<TsType> {
        target_parts
            .iter()
            .filter_map(|part| if part.kind == SINGLE { child(part, "typeArguments") } else { Some(*part) })
            .filter_map(|generics| find(generics, "typeArgumentList"))
            .flat_map(|list| children(list, "typeArgument"))
            .map(|argument| self.bind(&parse(leaves(argument))))
            .collect()
    }

    pub(super) fn context_sigs(&self, callee: &'t SyntaxNode) -> Vec<Sig> {
        let found = parts(callee);
        if let Some(name) = member_name(&found) {
            return self.find_member(&non_null(self.type_of(found[0])), &name).map(|member| if member.sigs.is_empty() { callable(&member.ty) } else { member.sigs }).unwrap_or_default();
        }
        callable(&self.type_of(callee))
    }

    /// The signatures of a callee typed as an intersection of function types, none when a part of
    /// it is no written function type: that part may add a signature that is not read here.
    pub(super) fn intersected_sigs(&self, callee: &'t SyntaxNode) -> Vec<Sig> {
        let found = parts(callee);
        let ty = match member_name(&found) {
            Some(name) => self.find_member(&non_null(self.type_of(found[0])), &name).map(|member| member.ty),
            None => Some(self.type_of(callee)),
        };
        let Some(TsType::Inter(intersected)) = ty else { return Vec::new() };
        let written = intersected.iter().all(|part| matches!(part, TsType::Fn(_)));
        if written { intersected.iter().flat_map(callable).collect() } else { Vec::new() }
    }

    fn argument_types(&self, arguments: &[&'t SyntaxNode], sigs: &[Sig]) -> Vec<TsType> {
        let function = |argument: &'t SyntaxNode| is_function_argument(argument);
        // the arguments that are no function decide the overload, and with it the types that the
        // parameters of the others get
        let values = self.value_types(arguments);
        let context = fitting(sigs, &values)
            .filter(|sig| arguments.iter().enumerate().all(|(index, argument)| function(argument) || settles(sigs, &values, index, sig)));
        let context = context.map(|sig| apply_sig(&Sig { type_params: Vec::new(), ..sig.clone() }, &inferred(sig, &values), None));
        let mut types = values;
        for (index, argument) in arguments.iter().enumerate().filter(|(_, argument)| !exprs::is_spread(argument) && function(argument)) {
            let value = exprs::argument_value(argument);
            if let Some(param) = context.as_ref().and_then(|sig| sig.params.get(index)) {
                self.contextualize_function(value, &param.ty);
            }
            types[index] = self.type_of(value);
        }
        types
    }

    /// The types of the arguments that are no function, unknown for one that is or is spread.
    pub(super) fn value_types(&self, arguments: &[&'t SyntaxNode]) -> Vec<TsType> {
        arguments
            .iter()
            .map(|argument| if exprs::is_spread(argument) || is_function_argument(argument) { TsType::Unknown } else { self.type_of(exprs::argument_value(argument)) })
            .collect()
    }

    fn contextualize_function(&self, node: &SyntaxNode, expected: &TsType) {
        let (TsType::Fn(sig), Some(function)) = (expected, function_of(node)) else {
            return;
        };
        for (parameter, param) in context_parameters(function).into_iter().zip(&sig.params) {
            self.contextualize(parameter, param.ty.clone());
        }
    }
}

fn via_type(callee: &TsType, args: &[TsType]) -> Option<Call> {
    let name = if let TsType::Typeof(name, _) = callee { name.clone() } else { String::new() };
    pick(&callable(callee), args).map(|(sig, returns)| Call { owner: String::new(), name, sig, returns, is_static: true })
}

pub(super) fn constructed_name(target: &SyntaxNode) -> Option<&SyntaxNode> {
    if exprs::is_name_kind(&target.kind) {
        return Some(target);
    }
    let found = parts(target);
    if found.is_empty() || member_name(&found).is_some() {
        return None;
    }
    constructed_name(found[0])
}

pub(super) fn constructors(sym: &Sym) -> Vec<Sig> {
    sym.of(DeclKind::Class).into_iter().flat_map(|located| located.decl.header.constructs.iter().map(|sig| apply_sig(sig, &Subst::new(), Some(&located.scope)))).collect()
}

fn is_function_argument(argument: &SyntaxNode) -> bool {
    function_of(exprs::argument_value(argument)).is_some()
}

fn function_of(node: &SyntaxNode) -> Option<&SyntaxNode> {
    if node.kind == "arrowFunctionDeclaration" {
        return Some(node);
    }
    let found = parts(node);
    let wrapper = found.len() == 1 || node.kind == "anonymousFunction";
    if wrapper { found.first().and_then(|first| function_of(first)) } else { None }
}

fn context_parameters(function: &SyntaxNode) -> Vec<&SyntaxNode> {
    if let Some(arrow) = child(function, "arrowFunctionParameters").filter(|arrow| child(arrow, "propertyName").is_some()) {
        return vec![arrow];
    }
    find(function, "formalParameterList").map(|list| children(list, "formalParameterArg")).unwrap_or_default()
}

/// The call signatures of a value of type `ty`.
pub fn callable(ty: &TsType) -> Vec<Sig> {
    match ty {
        TsType::Fn(sig) => vec![sig.as_ref().clone()],
        TsType::Typeof(_, reference) => {
            let Some(sym) = reference.as_ref().and_then(|reference| reference.sym()) else {
                return Vec::new();
            };
            let functions = sym.of(DeclKind::Function);
            // the implementation of an overloaded function is not callable: only its overloads are
            let overloaded = functions.iter().any(|located| !located.decl.has(Decl::IMPLEMENTATION));
            functions
                .into_iter()
                .filter(|located| !(overloaded && located.decl.has(Decl::IMPLEMENTATION)))
                .flat_map(|located| located.decl.header.calls.iter().map(|sig| apply_sig(sig, &Subst::new(), Some(&located.scope))))
                .collect()
        }
        TsType::Named(_, args, reference) => {
            let Some(sym) = reference.as_ref().and_then(|reference| reference.sym()) else {
                return Vec::new();
            };
            sym.types()
                .into_iter()
                .flat_map(|located| {
                    let subst = substitution(&located.decl.header.type_params, args);
                    located.decl.header.calls.iter().map(move |sig| apply_sig(sig, &subst, Some(&located.scope)))
                })
                .collect()
        }
        TsType::Obj(members) => members.iter().filter(|member| member.name == "()").flat_map(|member| member.sigs.iter().cloned()).collect(),
        _ => Vec::new(),
    }
}

/// The first of `sigs` that fits `args`, and what it returns for them.
pub fn pick(sigs: &[Sig], args: &[TsType]) -> Option<(Sig, TsType)> {
    fitting(sigs, args).map(|sig| {
        let settled = |index: usize| matches!(args[index], TsType::Fn(_)) || settles(sigs, args, index, sig);
        let same_name = sigs.iter().filter(|other| other.accepts(args.len())).all(|other| other.returns.name() == sig.returns.name());
        let known = same_name || (0..args.len()).all(settled);
        (sig.clone(), if known { returns(sig, args) } else { TsType::Unknown })
    })
}

fn fitting<'s>(sigs: &'s [Sig], args: &[TsType]) -> Option<&'s Sig> {
    let applies = |sig: &&Sig| sig.accepts(args.len()) && compatible(sig, args);
    // as the compiler does, first the overloads that take each `any` as it is: a later generic one
    // goes before an earlier one that asks an `any` argument for a type
    let strict = || sigs.iter().filter(applies).find(|sig| keeps_any(sig, args));
    let any = args.iter().any(|arg| arg.name() == Some("any"));
    any.then(strict).flatten().or_else(|| sigs.iter().find(applies))
}

/// Whether every `any` argument meets a parameter typed `any`, `unknown` or a type parameter of
/// `sig` that no callback writes another type for: the written type is then the inferred one.
fn keeps_any(sig: &Sig, args: &[TsType]) -> bool {
    let takes = |param: &Param| element_type(param).name().is_some_and(|name| matches!(name, "any" | "unknown") || (sig.type_params.iter().any(|own| own == name) && !written_by_a_callback(sig, args, name)));
    args.iter().enumerate().filter(|(_, arg)| arg.name() == Some("any")).all(|(index, _)| parameter(sig, index).is_none_or(takes))
}

/// Whether a function among `args` has a parameter of a known type other than `any` where `sig`
/// asks for one of type `name`.
fn written_by_a_callback(sig: &Sig, args: &[TsType], name: &str) -> bool {
    let written = |declared: &Param, given: &Param| declared.ty.name() == Some(name) && given.ty.is_known() && given.ty.name() != Some("any");
    args.iter().enumerate().any(|(index, arg)| match (parameter(sig, index).map(element_type), arg) {
        (Some(TsType::Fn(declared)), TsType::Fn(given)) => declared.params.iter().zip(&given.params).any(|(declared, given)| written(declared, given)),
        _ => false,
    })
}

/// Whether the argument at `index` leaves no doubt that the call picks `sig`: the other overloads
/// take the same there, or it has the very type that `sig` asks for.
fn settles(sigs: &[Sig], args: &[TsType], index: usize, sig: &Sig) -> bool {
    let asked = |sig: &Sig| parameter(sig, index).map(|param| element_type(param).print());
    let own = asked(sig);
    let is_free = own.as_ref().is_some_and(|name| sig.type_params.contains(name));
    is_free
        || own.as_ref() == Some(&widen(args[index].clone()).print())
        || sigs.iter().filter(|other| other.accepts(args.len())).all(|other| asked(other) == own)
}

/// The type one argument has for `param`: the element of a rest parameter.
pub(super) fn element_type(param: &Param) -> &TsType {
    match (&param.ty, param.rest) {
        (TsType::Arr(element), true) => element.as_ref(),
        (ty, _) => ty,
    }
}

pub(super) fn parameter(sig: &Sig, index: usize) -> Option<&Param> {
    sig.params.get(index).or_else(|| if sig.is_varargs() { sig.params.last() } else { None })
}

pub(super) fn compatible(sig: &Sig, args: &[TsType]) -> bool {
    args.iter().enumerate().all(|(index, arg)| parameter(sig, index).is_none_or(|param| !clash(element_type(param), arg)))
}

fn clash(declared: &TsType, argument: &TsType) -> bool {
    let widened = widen(argument.clone());
    widened.is_primitive() && ((declared.is_primitive() && widened.print() != declared.print()) || (!is_nullish(&widened) && is_object(declared)))
}

/// The interfaces of the library that a primitive has.
const PRIMITIVE_INTERFACES: [&str; 8] = ["String", "Number", "Boolean", "BigInt", "Symbol", "Object", "Iterable", "ArrayLike"];
/// The members that a string or every value has.
const PRIMITIVE_MEMBERS: [&str; 3] = ["length", "toString", "valueOf"];

/// Whether a value of type `declared` is never a primitive: an array, a function, a class, or an
/// interface that asks for a member of its own.
fn is_object(declared: &TsType) -> bool {
    match declared {
        TsType::Arr(_) | TsType::Tuple(_) | TsType::Fn(_) => true,
        TsType::Named(name, _, _) if !PRIMITIVE_INTERFACES.contains(&name.as_str()) => sym_of_type(declared).is_some_and(|sym| {
            let asks = |member: &Member| !member.has(Member::OPTIONAL) && !PRIMITIVE_MEMBERS.contains(&member.name.as_str());
            !sym.of(DeclKind::Class).is_empty() || sym.of(DeclKind::Interface).iter().any(|located| located.decl.members.iter().any(asks))
        }),
        _ => false,
    }
}

fn returns(sig: &Sig, args: &[TsType]) -> TsType {
    if sig.type_params.is_empty() {
        return sig.returns.clone();
    }
    apply(&sig.returns, &inferred(sig, args), None)
}

/// What the arguments say of the type parameters of `sig`, unknown for one they say nothing of.
/// The values say it first: what a callback returns may be narrower.
fn inferred(sig: &Sig, args: &[TsType]) -> Subst {
    let mut inferred = Subst::new();
    let (functions, values): (Vec<_>, Vec<_>) = args.iter().enumerate().partition(|(_, arg)| matches!(arg, TsType::Fn(_)));
    for (index, arg) in values.into_iter().chain(functions) {
        if let Some(param) = parameter(sig, index) {
            unify(element_type(param), arg, &sig.type_params, &mut inferred);
        }
    }
    for name in &sig.type_params {
        inferred.entry(name.clone()).or_insert(TsType::Unknown);
    }
    inferred
}

fn unify(declared: &TsType, argument: &TsType, params: &[String], out: &mut Subst) {
    match (declared, argument) {
        (TsType::Named(name, args, _), _) => {
            if args.is_empty() && params.contains(name) {
                out.entry(name.clone()).or_insert_with(|| widen(argument.clone()));
            } else if let TsType::Named(other, given, _) = argument
                && other == name {
                    for (declared, given) in args.iter().zip(given) {
                        unify(declared, given, params, out);
                    }
                }
        }
        (TsType::Arr(element), TsType::Arr(other)) => unify(element, other, params, out),
        (TsType::Fn(sig), TsType::Fn(other)) => unify(&sig.returns, &other.returns, params, out),
        (TsType::Union(parts), _) => {
            for part in parts.iter().filter(|part| !is_nullish(part)) {
                unify(part, argument, params, out);
            }
        }
        _ => {}
    }
}
