//! Whether what a function or a variable declares takes `any`. A function without a result of its
//! own takes that of the type its place expects: the annotation of the variable or field it
//! initializes, a cast, the parameter it is an argument of, the property of a typed object literal.

use super::calls::{callable, compatible, constructed_name, constructors, element_type, parameter};
use super::{Typer, awaited};
use crate::domain::types::exprs::{self, SINGLE, token};
use crate::domain::types::instantiate::{Subst, apply_sig};
use crate::domain::types::members::is_nullish;
use crate::domain::types::model::{DeclKind, Sig, TsType};
use crate::domain::types::outline::of_annotation;
use crate::domain::types::parse::parse;
use crate::domain::types::read::sigs;
use crate::domain::types::refs::{bases, sym_of_type};
use crate::domain::types::takes_any::{Judge, Returning, Takes};
use crate::domain::types::tree::{child, children, has_token, leaves, parts, text, unquote};
use ward_analysis_api::domain::ir::SyntaxNode;

const TYPE_ANNOTATION: &str = "typeAnnotation";
const CALL_SIGNATURE: &str = "callSignature";

/// How deep the intersections and bases of a function type are read.
const MAX_DEPTH: usize = 8;

/// The type that the place of an expression expects.
enum Expected {
    /// The place declares none.
    Nothing,
    /// The place declares one that cannot be read.
    Unreadable,
    /// The declared type, with the type parameters of the signature that declares it.
    Type(TsType, Vec<String>),
}

impl Expected {
    fn of(ty: TsType) -> Self {
        if ty == TsType::Unknown { Self::Unreadable } else { Self::Type(ty, Vec::new()) }
    }

    /// The type of an annotation, when there is one.
    fn annotation(typer: &Typer<'_>, holder: &SyntaxNode) -> Self {
        child(holder, TYPE_ANNOTATION).map_or(Self::Nothing, |annotation| Self::of(typer.bind(&sigs::annotated(Some(annotation)))))
    }
}

/// Whether `node` is a function with a body of its own.
pub(super) fn is_function(node: &SyntaxNode) -> bool {
    match node.kind.as_str() {
        "arrowFunctionDeclaration" | "functionDeclaration" | "generatorMethod" | "getAccessor" => true,
        "anonymousFunction" => has_token(node, "function"),
        "propertyMemberDeclaration" => child(node, CALL_SIGNATURE).is_some(),
        _ => false,
    }
}

fn returning(function: &SyntaxNode) -> Returning {
    let words = child(function, "propertyMemberBase").unwrap_or(function);
    Returning { is_async: has_token(words, "async"), is_generator: has_token(function, "*") }
}

/// The type parameters that `node` declares.
fn declared_generics(node: &SyntaxNode) -> Vec<String> {
    let mut names = sigs::type_params(child(node, "typeParameters"));
    names.extend(sigs::type_params(child(node, CALL_SIGNATURE).and_then(|signature| child(signature, "typeParameters"))));
    names
}

impl<'t> Typer<'t> {
    /// Whether what `node` declares takes `any`: the result of a function, the type of a variable.
    /// None when it declares nothing.
    pub fn declared_takes(&self, node: &'t SyntaxNode) -> Option<Takes> {
        if node.kind == "variableDeclaration" {
            let annotation = child(node, TYPE_ANNOTATION)?;
            return Some(self.judge(node, Vec::new()).takes(&self.bind(&of_annotation(annotation))));
        }
        is_function(node).then(|| self.result_takes(node)).flatten()
    }

    fn judge(&self, node: &SyntaxNode, mut generics: Vec<String>) -> Judge<'_> {
        let mut current = Some(node);
        while let Some(found) = current {
            generics.extend(declared_generics(found));
            current = self.model.parent(found);
        }
        Judge { unit: self.model, generics }
    }

    fn result_takes(&self, function: &'t SyntaxNode) -> Option<Takes> {
        let holder = child(function, CALL_SIGNATURE).unwrap_or(function);
        if let Some(annotation) = child(holder, TYPE_ANNOTATION) {
            // a type predicate gives a boolean, which the parser of a type does not read
            let written = sigs::of(holder);
            let result = if written.guard.is_some() { written.returns } else { of_annotation(annotation) };
            return Some(self.judge(function, Vec::new()).returned(&self.bind(&result), returning(function)));
        }
        match self.expected(function) {
            Expected::Nothing => None,
            Expected::Unreadable => Some(Takes::Unknown),
            Expected::Type(ty, generics) => self.signatures_take(function, &ty, generics),
        }
    }

    /// What the call signatures of the expected type `ty` say of the result of `function`.
    fn signatures_take(&self, function: &'t SyntaxNode, ty: &TsType, generics: Vec<String>) -> Option<Takes> {
        let mut judge = self.judge(function, generics);
        let mut answer = None;
        for member in judge.members(ty, 0).into_iter().filter(|member| !is_nullish(member)) {
            let Some(sigs) = call_signatures(&judge, &member, 0) else {
                answer = Some(answer.map_or(Takes::Unknown, |known: Takes| known.either(Takes::Unknown)));
                continue;
            };
            for sig in sigs {
                judge.generics.extend(sig.type_params.iter().cloned());
                let takes = judge.returned(&sig.returns, returning(function));
                answer = Some(answer.map_or(takes, |known| known.either(takes)));
            }
        }
        answer
    }
}

/// A signature that a call may apply.
struct Candidate {
    sig: Sig,
    /// The type parameters that written type arguments bind to, in order.
    bound: Vec<String>,
    /// The type parameters that are always left to inference.
    own: Vec<String>,
}

impl Candidate {
    /// The signature with `written` in its parameters, and the type parameters left to inference.
    fn written(self, written: &[TsType]) -> (Sig, Vec<String>) {
        let Self { sig, mut bound, mut own } = self;
        let subst: Subst = bound.iter().cloned().zip(written.iter().cloned()).collect();
        own.extend(bound.split_off(written.len().min(bound.len())));
        (apply_sig(&Sig { type_params: Vec::new(), ..sig }, &subst, None), own)
    }
}

/// The type that the parameter at `index` declares in the overloads that may apply: the one type
/// they agree on, or else any of them.
fn parameter_type(candidates: Vec<(Sig, Vec<String>)>, index: usize) -> Expected {
    let mut types: Vec<TsType> = Vec::new();
    let mut generics = Vec::new();
    for (sig, own) in candidates {
        let Some(ty) = parameter(&sig, index).map(element_type) else { continue };
        if !types.contains(ty) {
            types.push(ty.clone());
        }
        generics.extend(own);
    }
    match types.len() {
        0 => Expected::Unreadable,
        1 => match types.remove(0) {
            TsType::Unknown => Expected::Unreadable,
            ty => Expected::Type(ty, generics),
        },
        _ => Expected::Type(TsType::Union(types), generics),
    }
}

fn is_construction(call: &SyntaxNode) -> bool {
    parts(call).first().is_some_and(|first| token(first) == "new")
}

/// `f` of a callee written `f<T>`. A member keeps its type arguments beside its name.
fn without_type_arguments(callee: &SyntaxNode) -> &SyntaxNode {
    match parts(callee).as_slice() {
        [function, arguments] if arguments.kind == "typeArguments" => function,
        _ => callee,
    }
}

/// The call signatures of a value of type `member`: its own, those of each part of an
/// intersection, or else those an interface inherits. None when they are not known.
fn call_signatures(judge: &Judge<'_>, member: &TsType, depth: usize) -> Option<Vec<Sig>> {
    if depth > MAX_DEPTH || Judge::is_unread(member) {
        return None;
    }
    let inner: Vec<TsType> = if let TsType::Inter(parts) = member {
        parts.iter().flat_map(|part| judge.members(part, 0)).collect()
    } else {
        let own = callable(member);
        if !own.is_empty() {
            return Some(own);
        }
        inherited(member)
    };
    let found: Option<Vec<Vec<Sig>>> = inner.iter().map(|part| call_signatures(judge, part, depth + 1)).collect();
    found.map(|found| found.concat())
}

/// The types that the declarations of `ty` extend.
fn inherited(ty: &TsType) -> Vec<TsType> {
    let Some(sym) = sym_of_type(ty) else { return Vec::new() };
    sym.types().into_iter().flat_map(|located| bases(&located.decl, &located.scope)).collect()
}

/// The places that give an expression a type.
impl<'t> Typer<'t> {
    fn expected(&self, node: &'t SyntaxNode) -> Expected {
        // a method of an object literal stands where its property does
        if matches!(node.kind.as_str(), "generatorMethod" | "getAccessor") {
            return self.expected_property(node);
        }
        let Some(parent) = self.model.parent(node) else { return Expected::Nothing };
        match parent.kind.as_str() {
            "anonymousFunction" | "expressionSequence" => self.expected(parent),
            SINGLE => self.expected_in_expression(node, parent),
            "variableDeclaration" | "requiredParameter" | "optionalParameter" | "formalParameterArg" => Expected::annotation(self, parent),
            "initializer" => self.model.parent(parent).map_or(Expected::Nothing, |holder| Expected::annotation(self, holder)),
            "argument" => self.expected_argument(parent),
            "propertyAssignment" => self.expected_property(node),
            "arrayElement" => self.expected_element(parent),
            "returnStatement" => self.expected_returned(parent),
            "arrowFunctionBody" => self.model.parent(parent).map_or(Expected::Nothing, |outer| self.expected_result(outer)),
            _ => Expected::Nothing,
        }
    }

    fn expected_in_expression(&self, node: &'t SyntaxNode, parent: &'t SyntaxNode) -> Expected {
        let found = parts(parent);
        match found.as_slice() {
            [_] => self.expected(parent),
            [open, _, _] if token(open) == "(" => self.expected(parent),
            [_, operator, target] if token(operator) == "as" => {
                if text(target) == "const" { self.expected(parent) } else { Expected::of(self.bind(&parse(leaves(target)))) }
            }
            [_, clause] if clause.kind == "satisfiesClause" => {
                child(clause, "type_").map_or(Expected::Unreadable, |ty| Expected::of(self.bind(&parse(leaves(ty)))))
            }
            [target, _] if target.kind == "typeArguments" => self.expected_cast(target),
            [left, operator, _] if token(operator) == "=" && !std::ptr::eq(*left, node) => Expected::of(self.type_of(left)),
            _ => Expected::Nothing,
        }
    }

    /// The type of a cast written `<T>value`.
    fn expected_cast(&self, target: &SyntaxNode) -> Expected {
        let written = child(target, "typeArgumentList").and_then(|list| child(list, "typeArgument"));
        written.map_or(Expected::Unreadable, |ty| Expected::of(self.bind(&parse(leaves(ty)))))
    }

    /// The type of the parameter that takes `argument`.
    fn expected_argument(&self, argument: &'t SyntaxNode) -> Expected {
        let mut list = self.model.parent(argument);
        while let Some(found) = list.filter(|found| found.kind != "arguments") {
            list = self.model.parent(found);
        }
        let Some((list, call)) = list.and_then(|list| Some((list, self.model.parent(list)?))) else { return Expected::Unreadable };
        let arguments = exprs::arguments(list);
        let Some(index) = arguments.iter().position(|other| std::ptr::eq(*other, argument)) else { return Expected::Unreadable };
        if self.calls_any(call) {
            // a callee that is `any` declares no parameter type, so the argument has none
            return Expected::Nothing;
        }
        parameter_type(self.candidates(call, &arguments), index)
    }

    /// Whether what the call or the `new` applies is declared `any`.
    fn calls_any(&self, call: &'t SyntaxNode) -> bool {
        let found = parts(call);
        let callee = if is_construction(call) { found.get(1).copied().and_then(constructed_name) } else { found.first().copied().map(without_type_arguments) };
        callee.is_some_and(|callee| self.is_any(callee))
    }

    /// The type of the property that the value or the method `node` of an object literal fills.
    fn expected_property(&self, node: &'t SyntaxNode) -> Expected {
        let Some(assignment) = self.model.parent(node).filter(|parent| parent.kind == "propertyAssignment") else {
            return Expected::Nothing;
        };
        let name = child(assignment, "propertyName")
            .or_else(|| child(node, "propertyName"))
            .or_else(|| child(node, "getter").and_then(|getter| child(getter, "classElementName")));
        let Some((literal, name)) = self.model.parent(assignment).zip(name.map(|name| unquote(&text(name)))) else {
            return Expected::Nothing;
        };
        match self.expected(literal) {
            Expected::Type(owner, generics) => self.member_of(node, &owner, &name, generics),
            other => other,
        }
    }

    fn member_of(&self, node: &SyntaxNode, owner: &TsType, name: &str, generics: Vec<String>) -> Expected {
        let judge = self.judge(node, generics.clone());
        let owners: Vec<TsType> = judge.members(owner, 0).into_iter().filter(|member| !is_nullish(member)).collect();
        if owners.iter().any(Judge::is_unread) {
            return Expected::Unreadable;
        }
        // the owners are the choices of a union, or the parameters of several overloads
        let found = owners.iter().filter_map(|owner| self.find_member(owner, name).or_else(|| self.find_member(owner, "[]")));
        let mut types: Vec<TsType> = found.map(|found| found.sigs.first().map_or(found.ty, |sig| TsType::Fn(Box::new(sig.clone())))).collect();
        types.dedup();
        let ty = match types.len() {
            0 => return Expected::Nothing,
            1 => types.remove(0),
            _ => TsType::Union(types),
        };
        match Expected::of(ty) {
            Expected::Type(ty, _) => Expected::Type(ty, generics),
            other => other,
        }
    }

    /// The type of an element of the array that `element` is part of.
    fn expected_element(&self, element: &'t SyntaxNode) -> Expected {
        let literal = self.model.parent(element).and_then(|list| self.model.parent(list));
        match literal.map_or(Expected::Nothing, |literal| self.expected(literal)) {
            Expected::Type(TsType::Arr(element), generics) => Expected::Type(*element, generics),
            Expected::Type(TsType::Named(name, mut args, _), generics) if args.len() == 1 && (name == "Array" || name == "ReadonlyArray") => {
                Expected::Type(args.remove(0), generics)
            }
            Expected::Type(..) => Expected::Unreadable,
            other => other,
        }
    }

    fn expected_returned(&self, statement: &SyntaxNode) -> Expected {
        let mut current = self.model.parent(statement);
        while let Some(found) = current.filter(|found| !is_function(found)) {
            current = self.model.parent(found);
        }
        current.map_or(Expected::Nothing, |function| self.expected_result(function))
    }

    /// The type that the written result of `function` expects of a value it returns.
    fn expected_result(&self, function: &SyntaxNode) -> Expected {
        let holder = child(function, CALL_SIGNATURE).unwrap_or(function);
        match Expected::annotation(self, holder) {
            Expected::Type(ty, generics) if returning(function).is_async => Expected::Type(awaited(ty), generics),
            other => other,
        }
    }
}

/// The signatures of the calls that arguments stand in, as the callee declares them.
impl<'t> Typer<'t> {
    /// The overloads of the callee that may apply to the call, each with the type arguments the
    /// call writes in its parameters and the type parameters that are left to inference. These stay
    /// in the parameters: what inference gives them declares nothing.
    fn candidates(&self, call: &'t SyntaxNode, arguments: &[&'t SyntaxNode]) -> Vec<(Sig, Vec<String>)> {
        let written = self.written_arguments(call);
        let mut found = if is_construction(call) { self.class_signatures(call) } else { self.function_signatures(call, written.len()) };
        found.retain(|candidate| candidate.sig.accepts(arguments.len()));
        let values = self.value_types(arguments);
        if found.iter().any(|candidate| compatible(&candidate.sig, &values)) {
            found.retain(|candidate| compatible(&candidate.sig, &values));
        }
        found.into_iter().map(|candidate| candidate.written(&written)).collect()
    }

    /// The signatures of the callee that take as many type arguments as the call writes.
    fn function_signatures(&self, call: &'t SyntaxNode, written: usize) -> Vec<Candidate> {
        let Some(callee) = parts(call).first().copied() else { return Vec::new() };
        let callee = without_type_arguments(callee);
        let mut sigs = self.context_sigs(callee);
        if sigs.is_empty() {
            sigs = self.intersected_sigs(callee);
        }
        let sigs = sigs.into_iter();
        sigs.filter(|sig| sig.type_params.len() >= written).map(|sig| Candidate { bound: sig.type_params.clone(), own: Vec::new(), sig }).collect()
    }

    /// The constructors of the class that a `new` names. Written types bind to the type parameters
    /// of the class.
    fn class_signatures(&self, call: &'t SyntaxNode) -> Vec<Candidate> {
        let Some(name) = parts(call).get(1).copied().and_then(constructed_name) else { return Vec::new() };
        let TsType::Typeof(_, Some(reference)) = self.type_of(name) else { return Vec::new() };
        let Some(sym) = reference.sym() else { return Vec::new() };
        let bound: Vec<String> = sym.of(DeclKind::Class).into_iter().flat_map(|located| located.decl.header.type_params.clone()).collect();
        constructors(&sym).into_iter().map(|sig| Candidate { bound: bound.clone(), own: sig.type_params.clone(), sig }).collect()
    }

    /// The type arguments written on a call or a `new`.
    fn written_arguments(&self, call: &SyntaxNode) -> Vec<TsType> {
        let found = parts(call);
        let holder = if is_construction(call) { found.clone() } else { found.first().map(|callee| parts(callee)).unwrap_or_default() };
        holder
            .into_iter()
            .filter_map(|part| if matches!(part.kind.as_str(), "typeArguments" | "typeGeneric") { child(part, "typeArgumentList") } else { Some(part) })
            .filter(|part| part.kind == "typeArgumentList")
            .flat_map(|list| children(list, "typeArgument"))
            .map(|argument| self.bind(&parse(leaves(argument))))
            .collect()
    }
}
