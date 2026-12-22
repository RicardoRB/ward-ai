//! The signature a call or a `new` picks, as 0.12.x `CallTyper`, `ConstructTyper`,
//! `ArgumentTyper`, `Calls`, `Callables` and `ParamContext` choose it.

use super::Typer;
use crate::domain::types::exprs::{self, SINGLE, member_name, name_of};
use crate::domain::types::instantiate::{Subst, apply, apply_sig};
use crate::domain::types::literals::widen;
use crate::domain::types::members::{is_nullish, substitution};
use crate::domain::types::model::{Decl, DeclKind, Param, Sig, TsType};
use crate::domain::types::operators::non_null;
use crate::domain::types::parse::parse;
use crate::domain::types::program::Sym;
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
        match (name_of(callee), member_name(&callee_parts)) {
            (None, Some(name)) => self.via_member(&callee_parts, name, &types),
            (None, None) => via_type(&self.type_of(callee), &types),
            (Some(target), _) => self.via_name(target, &types),
        }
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
        if call.returns.is_known() {
            return Some(call);
        }
        let inferred = self.return_of(self.declaration(name));
        Some(Call { returns: inferred, is_static: true, ..call })
    }

    fn declaration(&self, name: &SyntaxNode) -> Option<&'t SyntaxNode> {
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
        let chosen = Sig { type_params: declared.type_params, params: declared.params, returns: instance.clone(), guard: None };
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

    fn context_sigs(&self, callee: &'t SyntaxNode) -> Vec<Sig> {
        let found = parts(callee);
        if let Some(name) = member_name(&found) {
            return self.find_member(&non_null(self.type_of(found[0])), &name).map(|member| if member.sigs.is_empty() { callable(&member.ty) } else { member.sigs }).unwrap_or_default();
        }
        callable(&self.type_of(callee))
    }

    fn argument_types(&self, arguments: &[&'t SyntaxNode], sigs: &[Sig]) -> Vec<TsType> {
        let fitting: Vec<&Sig> = sigs.iter().filter(|sig| sig.accepts(arguments.len())).collect();
        let mut types = Vec::new();
        for (index, argument) in arguments.iter().enumerate() {
            let value = exprs::argument_value(argument);
            if exprs::is_spread(argument) {
                types.push(TsType::Unknown);
                continue;
            }
            if let Some(param) = fitting.first().and_then(|sig| sig.params.get(index)) {
                self.contextualize_function(value, &param.ty);
            }
            types.push(self.type_of(value));
        }
        types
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

fn constructed_name(target: &SyntaxNode) -> Option<&SyntaxNode> {
    if exprs::is_name_kind(&target.kind) {
        return Some(target);
    }
    let found = parts(target);
    if found.is_empty() || member_name(&found).is_some() {
        return None;
    }
    constructed_name(found[0])
}

fn constructors(sym: &Sym) -> Vec<Sig> {
    sym.of(DeclKind::Class).into_iter().flat_map(|located| located.decl.header.constructs.iter().map(|sig| apply_sig(sig, &Subst::new(), Some(&located.scope)))).collect()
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
    sigs.iter().find(|sig| sig.accepts(args.len()) && compatible(sig, args)).map(|sig| (sig.clone(), returns(sig, args)))
}

fn parameter(sig: &Sig, index: usize) -> Option<&Param> {
    sig.params.get(index).or_else(|| if sig.is_varargs() { sig.params.last() } else { None })
}

fn compatible(sig: &Sig, args: &[TsType]) -> bool {
    args.iter().enumerate().all(|(index, arg)| parameter(sig, index).is_none_or(|param| !clash(&param.ty, arg)))
}

fn clash(declared: &TsType, argument: &TsType) -> bool {
    let widened = widen(argument.clone());
    declared.is_primitive() && widened.is_primitive() && widened.print() != declared.print()
}

fn returns(sig: &Sig, args: &[TsType]) -> TsType {
    if sig.type_params.is_empty() {
        return sig.returns.clone();
    }
    let mut inferred = Subst::new();
    for (index, arg) in args.iter().enumerate() {
        if let Some(param) = parameter(sig, index) {
            let declared = match (&param.ty, param.rest) {
                (TsType::Arr(element), true) => element.as_ref(),
                (ty, _) => ty,
            };
            unify(declared, arg, &sig.type_params, &mut inferred);
        }
    }
    for name in &sig.type_params {
        inferred.entry(name.clone()).or_insert(TsType::Unknown);
    }
    apply(&sig.returns, &inferred, None)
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
