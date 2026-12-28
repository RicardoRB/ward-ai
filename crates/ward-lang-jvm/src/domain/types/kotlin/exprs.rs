//! Types Kotlin expressions by their shape, and the member accesses and calls that resolve to
//! declared members, as 0.12.x `KotlinExpressions`, `KotlinCalls`, `KotlinLiterals` and
//! `KotlinNamedTypes` do.
use crate::domain::tree_shapes::BINARY_PARTS;
use super::names;
use super::typer::{KotlinTyper, is_value};
use crate::domain::types::classes::Classes;
use crate::domain::types::hierarchy::Found;
use crate::domain::types::jtype::{JType, NULL, STRING, promote};
use crate::domain::types::model::{CONSTRUCTOR, JvmMethod};
use crate::domain::types::overload::Argument;
use crate::domain::types::syntax::{child, children, find, text};
use crate::domain::types::typer::Typed;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{ConstantValue, Nullness};

const POSTFIX: &str = "postfixUnaryExpression";
const SIMPLE: &str = "simpleIdentifier";
const EXPRESSION: &str = "expression";
const ADDITIVE: &str = "additiveExpression";
const BOOLEAN_OPERATIONS: [&str; 4] = ["comparison", "equalityComparison", "conjunction", "disjunction"];
const ARITHMETIC: [&str; 2] = [ADDITIVE, "multiplicativeExpression"];

/// Typing expressions.
impl KotlinTyper {
    pub(super) fn expr(&mut self, node: &SyntaxNode) -> Typed {
        let typed = if is_as_cast(node) { self.cast(node) } else { self.dispatch(node) };
        self.typer.record(node, &typed);
        typed
    }

    fn dispatch(&mut self, node: &SyntaxNode) -> Typed {
        match node.kind.as_str() {
            POSTFIX => return self.postfix(node, None),
            "atomicExpression" => return self.atomic(node),
            _ => {}
        }
        if node.children.len() == 1 && !node.children[0].children.is_empty() {
            return self.expr(&node.children[0]);
        }
        let mut operands = Vec::new();
        for part in node.children.iter().filter(|part| !part.children.is_empty()) {
            let typed = self.expr(part);
            if !part.kind.to_lowercase().contains("operat") {
                operands.push(typed);
            }
        }
        if BOOLEAN_OPERATIONS.contains(&node.kind.as_str()) {
            return Typed::of(JType::primitive("boolean"));
        }
        if ARITHMETIC.contains(&node.kind.as_str()) { arithmetic(node, &operands) } else { Typed::default() }
    }

    fn atomic(&mut self, node: &SyntaxNode) -> Typed {
        let Some(head) = node.children.first() else { return Typed::default() };
        match head.kind.as_str() {
            "literalConstant" => non_null_literal(head),
            SIMPLE => self.name(head),
            "parenthesizedExpression" => child(head, EXPRESSION).map(|inner| self.expr(inner)).unwrap_or_default(),
            _ => {
                self.walk(head);
                Typed::default()
            }
        }
    }

    /// Types the operand of an `as` cast and records the class its target names.
    fn cast(&mut self, node: &SyntaxNode) -> Typed {
        self.expr(&node.children[0]);
        let target = &node.children[2];
        let written = text(target);
        if !written.is_empty() && written.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            let exists = |name: &str| self.typer.classes.exists(name);
            if let Some(ty) = names::named(&[written], Vec::new(), false, &self.typer.scope, &exists) {
                self.typer.record(target, &Typed::of(ty));
            }
        }
        Typed::default()
    }

    fn name(&mut self, identifier: &SyntaxNode) -> Typed {
        let name = text(identifier);
        if let Some(binding) = self.binding(identifier).filter(|binding| is_value(binding)) {
            let declaration = binding.declaration.start_offset();
            let ty = self.variable_at(binding).cloned().flatten();
            return Typed::maybe(ty).with_nullness(self.nullness.used(declaration, identifier));
        }
        let inherited = self.typer.scope.enclosing().iter().find_map(|owner| {
            let found = self.typer.classes.field(&self.typer.classes.self_type(owner), &name)?;
            Some(Typed::of(found.member.ty.substitute(&found.bindings)))
        });
        if let Some(found) = inherited {
            return found;
        }
        match self.typer.binary_name(&[&name]) {
            Some(binary) => Typed::naming(JType::class(&binary)),
            None => Typed { package: Some(name), ..Typed::default() },
        }
    }

    fn postfix(&mut self, node: &SyntaxNode, receiver: Option<Typed>) -> Typed {
        let parts = &node.children;
        let call = parts.get(1).and_then(call_of);
        let mut current = self.head(parts, receiver, call);
        for operation in parts.iter().skip(if call.is_some() { 2 } else { 1 }) {
            if let Some(access) = find(operation, POSTFIX).filter(|_| find(operation, "memberAccessOperator").is_some()) {
                current = self.postfix(access, Some(current));
            }
        }
        // An operation such as !! or a call changes nullness, so only a bare name keeps its own.
        let result = if parts.len() > 1 { current.with_nullness(Nullness::Unknown) } else { current };
        self.typer.record(node, &result);
        result
    }

    fn head(&mut self, parts: &[SyntaxNode], receiver: Option<Typed>, call: Option<&SyntaxNode>) -> Typed {
        let Some(first) = parts.first() else { return Typed::default() };
        let written = if first.children.is_empty() { None } else { child(first, SIMPLE).map(text) };
        match (receiver, written, call) {
            (None, Some(name), Some(suffix)) => self.unqualified(&name, suffix),
            (None, _, _) => self.expr(first),
            (Some(_), None, _) => Typed::default(),
            (Some(receiver), Some(name), Some(suffix)) => self.member(&receiver, &name, suffix),
            (Some(receiver), Some(name), None) => self.read(&receiver, &name),
        }
    }
}

/// Typing calls and member accesses.
impl KotlinTyper {
    /// The types of the arguments of a call, none when a trailing lambda leaves it incomplete.
    fn arguments(&mut self, suffix: &SyntaxNode) -> Option<Vec<Argument>> {
        let values = child(suffix, "valueArguments").map(|list| children(list, "valueArgument")).unwrap_or_default();
        let arguments = values.into_iter().map(|argument| Argument::of(child(argument, EXPRESSION).map(|value| self.expr(value)).unwrap_or_default().ty)).collect();
        match child(suffix, "annotatedLambda") {
            Some(lambda) => {
                self.walk(lambda);
                None
            }
            None => Some(arguments),
        }
    }

    fn unqualified(&mut self, name: &str, suffix: &SyntaxNode) -> Typed {
        let Some(arguments) = self.arguments(suffix) else { return Typed::default() };
        let mut unread = Vec::new();
        for owner in self.typer.scope.enclosing().to_vec() {
            let mut candidates = self.typer.classes.lookup(&self.typer.classes.self_type(&owner), name, &mut unread);
            if !candidates.is_empty() {
                Classes::pass_on(&mut candidates, &unread);
                return self.finish(&candidates, &arguments);
            }
        }
        let Some(binary) = self.typer.binary_name(&[name]) else { return Typed::default() };
        let site = JType::class(&binary);
        let mut constructors = self.typer.classes.methods(&site, CONSTRUCTOR);
        // An unresolved function of an enclosing class may be what the name calls.
        Classes::pass_on(&mut constructors, &unread);
        let call = self.finish(&constructors, &arguments).call;
        let typed = Typed::of(site);
        match call {
            Some(found) => typed.with_call(found),
            None => typed,
        }
    }

    fn member(&mut self, receiver: &Typed, name: &str, suffix: &SyntaxNode) -> Typed {
        let arguments = self.arguments(suffix);
        let (Some(arguments), Some(site)) = (arguments, self.site_of(receiver)) else { return Typed::default() };
        let candidates = self.typer.classes.methods(&site, name);
        self.finish(&candidates, &arguments)
    }

    fn site_of(&self, receiver: &Typed) -> Option<JType> {
        receiver.named.clone().or_else(|| receiver.ty.as_ref().and_then(|ty| self.typer.site_of(ty)))
    }

    fn finish(&self, candidates: &[Found<JvmMethod>], arguments: &[Argument]) -> Typed {
        let Some(chosen) = self.typer.classes.select(candidates, arguments) else { return Typed::default() };
        let bound = self.typer.classes.infer(&chosen, arguments);
        let returned = chosen.member.returns.substitute(&chosen.bindings).substitute(&bound);
        let unresolved = mentions_variable(&returned) && !chosen.member.type_params.is_empty();
        let typed = if unresolved { Typed::default() } else { Typed::of(returned) };
        typed.with_call(chosen)
    }

    /// A property read: a field, a getter, or the method of that name that Kotlin maps to one.
    fn read(&self, receiver: &Typed, name: &str) -> Typed {
        let Some(site) = self.site_of(receiver) else { return Typed::default() };
        if let Some(found) = self.typer.classes.field(&site, name) {
            return Typed::of(found.member.ty.substitute(&found.bindings)).with_constant(found.member.constant);
        }
        if receiver.named.is_some() {
            return self.typer.classes.member_class(site.erased_name(), name).map(|binary| Typed::naming(JType::class(&binary))).unwrap_or_default();
        }
        let mut letters = name.chars();
        let suffix: String = letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default();
        [format!("get{suffix}"), format!("is{suffix}"), name.to_owned()]
            .iter()
            .map(|accessor| self.finish(&self.typer.classes.methods(&site, accessor), &[]))
            .find(|typed| typed.ty.is_some())
            .unwrap_or_default()
    }
}

/// The call suffix of a postfix operation, when it is a call.
fn call_of(operation: &SyntaxNode) -> Option<&SyntaxNode> {
    (operation.kind == "postfixUnaryOperation").then(|| child(operation, "callSuffix")).flatten()
}

/// Whether a node is `operand as Target`, a cast that is not `as?`.
fn is_as_cast(node: &SyntaxNode) -> bool {
    node.kind == "typeRHS" && node.children.len() == BINARY_PARTS && node.children[1].kind == "typeOperation" && text(&node.children[1]) == "as"
}

fn mentions_variable(ty: &JType) -> bool {
    match ty {
        JType::Var(_) => true,
        JType::Class { args, .. } => args.iter().any(mentions_variable),
        JType::Array(component) => mentions_variable(component),
        JType::Wildcard { bound, .. } => bound.as_deref().is_some_and(mentions_variable),
        JType::Primitive(_) => false,
    }
}

fn arithmetic(node: &SyntaxNode, operands: &[Typed]) -> Typed {
    let types: Option<Vec<&JType>> = operands.iter().map(|operand| operand.ty.as_ref()).collect();
    let Some(types) = types.filter(|types| !types.is_empty()) else { return Typed::default() };
    if node.kind == ADDITIVE && types.iter().any(|ty| ty.is_named(STRING)) {
        return Typed::of(JType::class(STRING));
    }
    let mut result = types[0].clone();
    for next in &types[1..] {
        let Some(promoted) = promote(&result, next) else { return Typed::default() };
        result = promoted;
    }
    Typed::of(result)
}

/// A literal is non-null, except the literal `null` itself.
fn non_null_literal(literal: &SyntaxNode) -> Typed {
    let written = text(literal);
    let typed = literal_of(&written);
    if written == "null" { typed } else { typed.with_nullness(Nullness::NonNull) }
}

fn literal_of(written: &str) -> Typed {
    if written.starts_with('"') {
        let plain = !written.contains('$') && !written.starts_with("\"\"\"");
        let constant = plain.then(|| ConstantValue::Text(written[1..written.len() - 1].to_owned()));
        return Typed::of(JType::class(STRING)).with_constant(constant);
    }
    match written {
        "true" | "false" => Typed::of(JType::primitive("boolean")).with_constant(Some(ConstantValue::Bool(written == "true"))),
        "null" => Typed::of(JType::class(NULL)),
        _ => number(written),
    }
}

fn digits(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_digit() || c == '_')
}

fn number(written: &str) -> Typed {
    if written.starts_with('\'') {
        return Typed::of(JType::primitive("char"));
    }
    if written.strip_suffix(['l', 'L']).is_some_and(digits) {
        return Typed::of(JType::primitive("long"));
    }
    if digits(written) {
        let value = written.replace('_', "").parse::<i64>().ok().map(ConstantValue::Long);
        return Typed::of(JType::primitive("int")).with_constant(value);
    }
    let float_body = |c: char| c.is_ascii_digit() || "_.eE+-".contains(c);
    if written.strip_suffix(['f', 'F']).is_some_and(|body| !body.is_empty() && body.chars().all(float_body)) {
        return Typed::of(JType::primitive("float"));
    }
    let double = written.split_once('.').is_some_and(|(whole, fraction)| {
        whole.chars().all(|c| c.is_ascii_digit() || c == '_') && !fraction.is_empty() && fraction.chars().all(|c| c.is_ascii_digit() || "_eE+-".contains(c))
    });
    if double { Typed::of(JType::primitive("double")) } else { Typed::default() }
}

#[cfg(test)]
mod tests {
    use super::literal_of;
    use crate::domain::types::jtype::JType;

    fn ty(written: &str) -> Option<JType> {
        literal_of(written).ty
    }

    #[test]
    fn types_each_kotlin_literal_form() {
        assert_eq!(ty("'c'"), Some(JType::primitive("char")));
        assert_eq!(ty("1_000L"), Some(JType::primitive("long")));
        assert_eq!(ty("12"), Some(JType::primitive("int")));
        assert_eq!(ty("1.5f"), Some(JType::primitive("float")));
        assert_eq!(ty("2e3F"), Some(JType::primitive("float")));
        assert_eq!(ty("1.5"), Some(JType::primitive("double")));
        assert_eq!(ty(".5e-3"), Some(JType::primitive("double")));
        assert_eq!(ty("0x1F"), None);
        assert_eq!(ty("1."), None);
        assert_eq!(ty("L"), None);
        assert!(literal_of("99999999999999999999").constant.is_none());
        assert!(literal_of("\"a$b\"").constant.is_none());
        assert!(literal_of("\"\"\"raw\"\"\"").constant.is_none());
        assert!(literal_of("\"plain\"").constant.is_some());
    }
}
