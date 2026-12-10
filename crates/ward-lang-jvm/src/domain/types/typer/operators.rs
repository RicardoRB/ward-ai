//! Types casts, conditionals, operators, indexing and switch expressions.
use super::{Typed, Typer};
use crate::domain::types::jtype::{JType, STRING, promote};
use crate::domain::types::syntax::{child, token};
use std::fmt::Write;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::ConstantValue;

const COMPARISONS: [&str; 8] = ["<", ">", "<=", ">=", "==", "!=", "&&", "||"];
const BITWISE: [&str; 3] = ["&", "|", "^"];

impl Typer {
    pub(super) fn index(&mut self, parts: &[SyntaxNode]) -> Typed {
        let array = self.expression(&parts[0], None);
        self.expression(&parts[2], None);
        match array.ty {
            Some(JType::Array(component)) => Typed::of(*component),
            _ => Typed::default(),
        }
    }

    pub(super) fn cast(&mut self, node: &SyntaxNode) -> Typed {
        let ty = child(node, "typeType").and_then(|written| self.written(written));
        if let Some(last) = node.children.last() {
            if last.kind == "expression" {
                self.expression(last, ty.as_ref());
            } else {
                self.walk(last);
            }
        }
        Typed::maybe(ty)
    }

    pub(super) fn ternary(&mut self, parts: &[SyntaxNode], target: Option<&JType>) -> Typed {
        self.expression(&parts[0], None);
        let yes = self.expression(&parts[2], target);
        let no = self.expression(&parts[4], target);
        Typed::maybe(self.unify(yes.ty.as_ref(), no.ty.as_ref()))
    }

    /// The common type of two branches, none when they have none that is known.
    pub(super) fn unify(&self, first: Option<&JType>, second: Option<&JType>) -> Option<JType> {
        let (a, b) = (first?, second?);
        if a == b {
            return Some(a.clone());
        }
        if a.is_null() {
            return Some(b.boxed());
        }
        if b.is_null() {
            return Some(a.boxed());
        }
        if let Some(numeric) = promote(a, b).filter(|_| a.is_primitive() || b.is_primitive()) {
            return Some(numeric);
        }
        self.common_superclass(&a.boxed(), &b.boxed())
    }

    fn common_superclass(&self, a: &JType, b: &JType) -> Option<JType> {
        let mut current = match a {
            JType::Class { name, .. } => Some(name.clone()),
            _ => None,
        };
        while let Some(name) = current {
            let candidate = JType::class(&name);
            if self.classes.assignable(b, &candidate, false) {
                return Some(candidate);
            }
            current = self.classes.find(&name).and_then(|class| class.superclass.clone()).map(|s| s.erased_name().to_owned());
        }
        None
    }

    pub(super) fn unary(operator: &str, operand: &Typed) -> Typed {
        if operator == "!" {
            return Typed::of(JType::primitive("boolean"));
        }
        let Some(ty) = &operand.ty else { return Typed::default() };
        if operator == "++" || operator == "--" {
            return Typed::of(ty.clone());
        }
        let typed = promote(ty, &JType::primitive("int")).map(Typed::of).unwrap_or_default();
        if operator == "-" {
            return typed.with_constant(operand.constant.clone().and_then(crate::domain::types::members::negate));
        }
        typed
    }

    pub(super) fn binary(&mut self, parts: &[SyntaxNode]) -> Typed {
        let left = self.expression(&parts[0], None);
        let right = self.expression(&parts[parts.len() - 1], None);
        let operator: String = parts[1..parts.len() - 1].iter().map(token).collect();
        if COMPARISONS.contains(&operator.as_str()) {
            return Typed::of(JType::primitive("boolean"));
        }
        match (&left.ty, &right.ty) {
            (Some(a), Some(b)) => arithmetic(&operator, (a, &left.constant), (b, &right.constant)),
            _ => Typed::default(),
        }
    }

    pub(super) fn switch_expression(&mut self, node: &SyntaxNode) -> Typed {
        self.collecting_yields();
        let mut results = Vec::new();
        for part in &node.children {
            match part.kind.as_str() {
                "expression" => {
                    self.expression(part, None);
                }
                "switchLabeledRule" => self.switch_rule(part, &mut results),
                _ => self.walk(part),
            }
        }
        results.extend(self.finish_yields());
        let mut merged = results.first().cloned().flatten();
        for next in results.iter().skip(1) {
            merged = self.unify(merged.as_ref(), next.as_ref());
        }
        Typed::maybe(merged)
    }

    fn switch_rule(&mut self, node: &SyntaxNode, results: &mut Vec<Option<JType>>) {
        for part in &node.children {
            if part.kind == "switchRuleOutcome" {
                part.children.iter().for_each(|statement| self.outcome(statement, results));
            } else {
                self.walk(part);
            }
        }
    }

    fn outcome(&mut self, statement: &SyntaxNode, results: &mut Vec<Option<JType>>) {
        let value = crate::domain::types::syntax::find(statement, "statement").and_then(|found| child(found, "expression"));
        match value {
            Some(value) if crate::domain::types::syntax::find(statement, "block").is_none() => {
                results.push(self.expression(value, None).ty);
            }
            _ => self.walk(statement),
        }
    }
}

fn arithmetic(operator: &str, left: (&JType, &Option<ConstantValue>), right: (&JType, &Option<ConstantValue>)) -> Typed {
    let (a, b) = (left.0, right.0);
    if operator == "+" && (a.is_named(STRING) || b.is_named(STRING)) {
        return Typed::of(JType::class(STRING)).with_constant(concat(left.1.as_ref(), right.1.as_ref()));
    }
    if operator.starts_with("<<") || operator.starts_with(">>") {
        return promote(a, &JType::primitive("int")).map(Typed::of).unwrap_or_default();
    }
    if BITWISE.contains(&operator) && a.unboxed().is_primitive_named("boolean") {
        return Typed::of(JType::primitive("boolean"));
    }
    let Some(promoted) = promote(a, b) else { return Typed::default() };
    let value = fold(operator, left.1.as_ref(), right.1.as_ref(), &promoted);
    Typed::of(promoted).with_constant(value)
}

fn concat(left: Option<&ConstantValue>, right: Option<&ConstantValue>) -> Option<ConstantValue> {
    let mut joined = String::new();
    for part in [left?, right?] {
        match part {
            ConstantValue::Text(text) => joined.push_str(text),
            ConstantValue::Bool(flag) => joined.push_str(&flag.to_string()),
            ConstantValue::Long(number) => write!(joined, "{number}").ok()?,
            ConstantValue::Double(_) => return None,
        }
    }
    Some(ConstantValue::Text(joined))
}

/// The value of an arithmetic operation, wrapped to the width of the promoted type.
fn fold(operator: &str, left: Option<&ConstantValue>, right: Option<&ConstantValue>, promoted: &JType) -> Option<ConstantValue> {
    let (left, right) = (left?, right?);
    if promoted.is_primitive_named("float") || promoted.is_primitive_named("double") {
        return fold_floating(operator, number(left)?, number(right)?);
    }
    let (ConstantValue::Long(a), ConstantValue::Long(b)) = (left, right) else { return None };
    fold_integral(operator, *a, *b, promoted)
}

fn number(value: &ConstantValue) -> Option<f64> {
    match value {
        ConstantValue::Long(whole) => Some(*whole as f64),
        ConstantValue::Double(real) => Some(*real),
        ConstantValue::Text(_) | ConstantValue::Bool(_) => None,
    }
}

fn fold_floating(operator: &str, a: f64, b: f64) -> Option<ConstantValue> {
    let value = match operator {
        "+" => a + b,
        "-" => a - b,
        "*" => a * b,
        "/" => a / b,
        _ => return None,
    };
    Some(ConstantValue::Double(value))
}

fn fold_integral(operator: &str, a: i64, b: i64, promoted: &JType) -> Option<ConstantValue> {
    let long = promoted.is_primitive_named("long");
    if !long && !promoted.is_primitive_named("int") {
        return None;
    }
    let value = match operator {
        "+" => a.wrapping_add(b),
        "-" => a.wrapping_sub(b),
        "*" => a.wrapping_mul(b),
        "/" if b != 0 => a.wrapping_div(b),
        "%" if b != 0 => a.wrapping_rem(b),
        "&" => a & b,
        "|" => a | b,
        "^" => a ^ b,
        _ => return None,
    };
    Some(ConstantValue::Long(if long { value } else { i64::from(value as i32) }))
}
