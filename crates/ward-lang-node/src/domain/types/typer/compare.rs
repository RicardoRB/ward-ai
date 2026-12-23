//! What a truthiness test, a comparison with a value, `typeof`, `instanceof` and a type predicate
//! keep of the members of a type.

use super::Typer;
use super::filter::{Subject, add};
use super::values::{Kind, kind_of, literal, literal_kind, nullish};
use crate::domain::types::exprs;
use crate::domain::types::model::{DeclKind, TsType};
use crate::domain::types::tree::{parts, text, unquote};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::Binding;

/// Whether a comparison held, and whether it was `==`, to which `null` and `undefined` are one.
#[derive(Clone, Copy)]
pub(super) struct Comparison {
    pub equal: bool,
    pub loose: bool,
}

impl Comparison {
    /// Whether `value` equals the literal `other`.
    fn matches(self, value: &str, other: &str) -> bool {
        value == other || (self.loose && nullish(value) && nullish(other))
    }
}

impl<'t> Typer<'t> {
    pub(super) fn truthy(&self, members: Vec<TsType>, subject: &Subject, outcome: bool) -> Option<Vec<TsType>> {
        let mut kept = Vec::new();
        for member in members {
            let stays = match subject {
                Subject::Name => truthiness(member, outcome)?,
                Subject::Property(property) => self.truthy_property(member, property, outcome)?,
            };
            kept.extend(stays);
        }
        Some(kept)
    }

    /// The member, unless its discriminant `property` cannot have the outcome.
    fn truthy_property(&self, member: TsType, property: &str, outcome: bool) -> Option<Vec<TsType>> {
        if member.name() == Some("any") {
            return Some(vec![member]);
        }
        if literal(&member).is_some_and(|value| nullish(&value)) {
            return Some(only_if(!outcome, member));
        }
        let values: Option<Vec<String>> = self.discriminant(&member, property)?.into_iter().collect();
        let possible = values.is_none_or(|values| values.iter().any(|value| falsy(value) != outcome));
        Some(only_if(possible, member))
    }

    /// What `member.property` is made of, each value none when it is no literal.
    fn discriminant(&self, member: &TsType, property: &str) -> Option<Vec<Option<String>>> {
        let found = self.find_member(member, property)?;
        let values = self.expand(&self.bind(&found.ty), 0);
        Some(values.iter().map(literal).collect())
    }

    pub(super) fn compared(
        &self,
        members: Vec<TsType>,
        (read, value): (&'t SyntaxNode, &'t SyntaxNode),
        comparison: Comparison,
        binding: &Binding,
    ) -> Option<Vec<TsType>> {
        if typeof_operand(read).is_some_and(|operand| self.is_name(operand, binding)) {
            return of_type(members, &unquote(&text(value)), comparison.equal);
        }
        let subject = self.subject(read, binding);
        if let (None, held @ ("true" | "false")) = (&subject, text(value).as_str()) {
            // `isCat(v) === true`
            return self.keep(members, read, comparison.equal == (held == "true"), binding);
        }
        if only_any(&members) {
            // `any` stays `any` whatever it or a part of it equals, but a constructor names a class
            let names_class = matches!(&subject, Some(Subject::Property(property)) if property == "constructor");
            return (!names_class).then_some(members);
        }
        let subject = subject?;
        let other = self.type_of(value);
        let Some(other) = literal(&other).or_else(|| self.enum_member(value)) else {
            // equal to a value of a wide type says nothing when it is false
            let wide = matches!(other.name(), Some("number" | "string" | "bigint"));
            return (!comparison.equal && wide).then_some(members);
        };
        let mut kept = Vec::new();
        for member in members {
            match &subject {
                Subject::Name => add(&mut kept, equal_to(member, &other, comparison)?),
                Subject::Property(property) => kept.extend(self.equal_property(member, property, &other, comparison)?),
            }
        }
        Some(kept)
    }

    /// `Color.Red`, the value of a member of an enum, as `expand` writes it.
    fn enum_member(&self, value: &'t SyntaxNode) -> Option<String> {
        let found = parts(value);
        if found.len() == 1 {
            return self.enum_member(found[0]);
        }
        exprs::member_name(&found)?;
        let sym = match self.type_of(found[0]) {
            TsType::Typeof(_, reference) => reference?.sym()?,
            _ => return None,
        };
        (!sym.of(DeclKind::Enum).is_empty()).then(|| self.type_of(value).name().map(str::to_owned)).flatten()
    }

    fn equal_property(&self, member: TsType, property: &str, other: &str, comparison: Comparison) -> Option<Vec<TsType>> {
        if member.name() == Some("any") {
            return Some(vec![member]);
        }
        if literal(&member).is_some_and(|value| nullish(&value)) {
            // `member?.property` is then `undefined`
            let stays = comparison.matches("undefined", other) == comparison.equal;
            return Some(only_if(stays, member));
        }
        let values = self.discriminant(&member, property)?.into_iter().collect::<Option<Vec<String>>>()?;
        let stays = if comparison.equal {
            values.iter().any(|value| comparison.matches(value, other))
        } else {
            !values.iter().all(|value| comparison.matches(value, other))
        };
        Some(only_if(stays, member))
    }

    pub(super) fn instance(&self, members: Vec<TsType>, class: &'t SyntaxNode, outcome: bool) -> Option<Vec<TsType>> {
        let instance = match self.type_of(class) {
            TsType::Typeof(name, reference) => TsType::Named(name, Vec::new(), reference),
            _ => TsType::named(text(class)),
        };
        self.of_class(members, std::slice::from_ref(&instance), outcome)
    }

    /// The members that are, or with a false `outcome` are not, one of `wanted`.
    fn of_class(&self, members: Vec<TsType>, wanted: &[TsType], outcome: bool) -> Option<Vec<TsType>> {
        // `any` stays `any` when it is an `Object` or a `Function`, which say nothing of its members
        let wide = wanted.iter().any(|class| matches!(class.name(), Some("Object" | "Function")));
        if members.iter().any(|member| member.name() == Some("unknown") || (member.name() == Some("any") && !wide)) {
            return Some(if outcome { wanted.to_vec() } else { members });
        }
        let is_wanted = |member: &TsType| wanted.iter().any(|class| self.is_a(member, &class.print(), 0));
        if members.iter().any(|member| member.name() == Some("any")) {
            return Some(members);
        }
        if outcome && members.iter().any(|member| !is_wanted(member) && kind_of(member).is_none()) {
            return None;
        }
        let kept: Vec<TsType> = members.into_iter().filter(|member| is_wanted(member) == outcome).collect();
        // none of the members is one: the value is one of them that is also a `wanted`
        (!outcome || !kept.is_empty()).then_some(kept)
    }

    /// Whether `member` is `name` or a class or interface that extends it.
    fn is_a(&self, member: &TsType, name: &str, depth: usize) -> bool {
        member.print() == name || (depth < MAX_DEPTH && self.bases_of(member).iter().any(|base| self.is_a(base, name, depth + 1)))
    }

    /// Whether `call` may return a type predicate: not when it declares another type, nor when what
    /// it calls is `any`.
    pub(super) fn may_be_predicate(&self, call: &'t SyntaxNode) -> bool {
        match self.call(call) {
            Some(known) => known.sig.guard.is_some() || !known.sig.returns.is_known(),
            None => parts(call).first().is_none_or(|callee| !self.is_any(callee)),
        }
    }

    /// Whether `expression` is `any`, as each member of an `any` is.
    fn is_any(&self, expression: &'t SyntaxNode) -> bool {
        let found = parts(expression);
        self.type_of(expression).name() == Some("any") || (exprs::member_name(&found).is_some() && self.is_any(found[0]))
    }

    /// What `test(name)` keeps, when the signature it calls is a type predicate.
    pub(super) fn predicate(
        &self,
        members: Vec<TsType>,
        (call, arguments): (&'t SyntaxNode, &'t SyntaxNode),
        outcome: bool,
        binding: &Binding,
    ) -> Option<Vec<TsType>> {
        let passed = |argument: &&'t SyntaxNode| self.is_name(exprs::argument_value(argument), binding);
        if only_any(&members) && (!exprs::arguments(arguments).iter().any(passed) || !self.may_be_predicate(call)) {
            return Some(members);
        }
        let guard = self.call(call)?.sig.guard?;
        let at = self.call(call)?.sig.params.iter().position(|param| param.name == guard.param)?;
        let argument = *exprs::arguments(arguments).get(at)?;
        let argument = exprs::argument_value(argument);
        if members.len() == 1 && matches!(self.subject(argument, binding), Some(Subject::Property(_))) {
            // `isText(name.title)` tells of the title, and of the name only which member of a union it is
            return Some(members);
        }
        if !self.is_name(argument, binding) || !guard.ty.is_known() {
            return None;
        }
        self.of_class(members, &self.expand(&guard.ty, 0), outcome)
    }
}

const MAX_DEPTH: usize = 8;

/// Whether the name is still `any`, which only a test of the name itself narrows.
pub(super) fn only_any(members: &[TsType]) -> bool {
    members.iter().all(|member| member.name() == Some("any"))
}

/// The operand of `typeof operand`.
fn typeof_operand(expression: &SyntaxNode) -> Option<&SyntaxNode> {
    match parts(expression).as_slice() {
        [only] => typeof_operand(only),
        [keyword, operand] if text(keyword) == "typeof" => Some(operand),
        _ => None,
    }
}

fn falsy(value: &str) -> bool {
    nullish(value) || matches!(value, "false" | "0" | "\"\"" | "0n")
}

/// The member alone when `stays`, else none.
fn only_if(stays: bool, member: TsType) -> Vec<TsType> {
    if stays { vec![member] } else { Vec::new() }
}

/// The member that stays when the name is truthy, or falsy.
fn truthiness(member: TsType, outcome: bool) -> Option<Vec<TsType>> {
    if matches!(member.name(), Some("unknown" | "any")) {
        return Some(vec![member]);
    }
    if member.name() == Some("boolean") {
        return Some(vec![TsType::named(if outcome { "true" } else { "false" })]);
    }
    if let Some(value) = literal(&member) {
        return Some(only_if(falsy(&value) != outcome, member));
    }
    if outcome {
        return Some(vec![member]);
    }
    let kind = kind_of(&member)?;
    Some(only_if(!matches!(kind, Kind::Object | Kind::Function), member))
}

/// What `member` can be when the name equals, or does not equal, the literal `other`.
fn equal_to(member: TsType, other: &str, comparison: Comparison) -> Option<Vec<TsType>> {
    if member.name() == Some("any") {
        return Some(vec![member]);
    }
    if member.name() == Some("unknown") {
        return Some(vec![if comparison.equal { TsType::named(other) } else { member }]);
    }
    if let Some(value) = literal(&member) {
        return Some(if comparison.matches(&value, other) == comparison.equal { vec![member] } else { Vec::new() });
    }
    if member.name() == Some("boolean") && matches!(other, "true" | "false") {
        let left = if (other == "true") == comparison.equal { "true" } else { "false" };
        return Some(vec![TsType::named(left)]);
    }
    if !comparison.equal {
        return Some(vec![member]);
    }
    let kind = kind_of(&member)?;
    Some(if literal_kind(other) == Some(kind) { vec![TsType::named(other)] } else { Vec::new() })
}

/// What `typeof name === wanted`, or `!==`, keeps.
fn of_type(members: Vec<TsType>, wanted: &str, equal: bool) -> Option<Vec<TsType>> {
    let mut kept = Vec::new();
    for member in members {
        let any = member.name() == Some("any");
        if any || member.name() == Some("unknown") {
            let primitive = matches!(wanted, "string" | "number" | "boolean" | "bigint" | "undefined");
            // `any` that is an object or a function stays `any`
            if !equal || (any && !primitive) {
                kept.push(member);
            } else if primitive {
                kept.push(TsType::named(wanted));
            } else {
                return None;
            }
        } else if (kind_of(&member)?.type_name() == wanted) == equal {
            kept.push(member);
        }
    }
    Some(kept)
}
