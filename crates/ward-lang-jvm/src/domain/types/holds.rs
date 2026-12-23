//! What the result of a method, or the object a constructor builds, holds, as far as its body
//! alone shows it. Names of classes are resolved in the scope of the declaration; calls are left
//! to be picked by overload when a use asks ([`super::held`]). A body that shows nothing of the
//! kind has no summary.
use super::jtype::{JType, STRING};
use super::literals;
use super::members::Variable;
use super::scope::{Exists, TypeScope};
use super::syntax::{child, children, name_of, text, token};
use super::written::Written;
use std::collections::HashSet;
use ward_analysis_api::domain::ir::SyntaxNode;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Summary {
    /// The values the `return`s give, or the one a constructor delegates to.
    Returns(Vec<Value>),
    /// The values a constructor that does nothing else assigns to fields.
    Assigns(Vec<Value>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Value {
    /// The argument of the parameter at this place, never assigned in the body.
    Parameter(usize),
    /// A field of the object, or a value reached from it.
    Field(String),
    /// `new class(args)`.
    New { class: String, args: Vec<Arg> },
    /// `this(args)`, or `super(args)`.
    Delegate { to_super: bool, args: Vec<Arg> },
    /// A call of the method itself or one of its overloads.
    Overload { args: Vec<Arg> },
    /// A literal, an array or what a parameter's method gives: nothing that is held.
    Plain,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Arg {
    pub value: Value,
    /// The type of the argument, when the source shows it; it picks the overload.
    pub ty: Option<JType>,
}

/// The declaration whose body is read.
pub(super) struct Declared<'a> {
    /// The `methodDeclaration` or `constructorDeclaration`.
    pub core: &'a SyntaxNode,
    pub body: &'a SyntaxNode,
    pub params: &'a [Variable],
    pub scope: &'a TypeScope,
    pub exists: Exists<'a>,
    pub owner: &'a str,
}

/// The summary of a constructor.
pub(super) fn constructed(declared: &Declared<'_>) -> Option<Summary> {
    let reader = Reader::new(declared);
    let statements: Vec<&SyntaxNode> = children(declared.body, "blockStatement")
        .into_iter()
        .map(|each| statement_expression(each))
        .collect::<Option<_>>()?;
    if let [only] = statements.as_slice()
        && let Some(delegated) = reader.delegation(only)
    {
        return Some(Summary::Returns(vec![delegated]));
    }
    let values: Vec<Value> = statements.iter().map(|each| reader.assigned(each)).collect::<Option<_>>()?;
    (!values.is_empty() && !values.contains(&Value::Unknown)).then_some(Summary::Assigns(values))
}

/// The summary of a method that returns a value.
pub(super) fn returned(declared: &Declared<'_>) -> Option<Summary> {
    let reader = Reader::new(declared);
    let mut values = Vec::new();
    for expression in returns_of(declared.body) {
        if is_null(expression) {
            continue;
        }
        let value = reader.value(expression);
        if value == Value::Unknown {
            return None;
        }
        values.push(value);
    }
    (!values.is_empty()).then_some(Summary::Returns(values))
}

/// The expression of a block statement that is nothing but an expression.
fn statement_expression(block_statement: &SyntaxNode) -> Option<&SyntaxNode> {
    let statement = child(block_statement, "statement")?;
    statement.children.first().filter(|c| c.kind == "expression")
}

/// The expressions of the `return`s of a body, those of lambdas and local classes left out.
fn returns_of(body: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    let mut pending = vec![body];
    while let Some(node) = pending.pop() {
        if node.kind == "statement" && node.children.first().is_some_and(|c| token(c) == "return") {
            found.extend(child(node, "expression"));
        }
        let own = node.children.iter().filter(|c| !matches!(c.kind.as_str(), "classBody" | "lambdaExpression"));
        pending.extend(own);
    }
    found
}

fn is_null(expression: &SyntaxNode) -> bool {
    text(expression) == "null"
}

/// The names a body declares, and those it assigns.
#[derive(Default)]
struct Names {
    locals: HashSet<String>,
    assigned: HashSet<String>,
}

impl Names {
    fn read(&mut self, node: &SyntaxNode) {
        match node.kind.as_str() {
            "variableDeclaratorId" => self.locals.extend(child(node, "identifier").map(text)),
            "localVariableDeclaration" | "resource" => self.locals.extend(child(node, "identifier").map(text)),
            "expression" if is_assignment(node) => self.assigned.extend(node.children.first().map(text)),
            _ => {}
        }
        node.children.iter().filter(|c| c.kind != "classBody").for_each(|c| self.read(c));
    }
}

fn is_assignment(expression: &SyntaxNode) -> bool {
    matches!(expression.children.as_slice(), [_, operator, _] if token(operator) == "=")
}

/// Reads the values of one body.
struct Reader<'a, 'd> {
    declared: &'d Declared<'a>,
    names: Names,
}

impl<'a, 'd> Reader<'a, 'd> {
    fn new(declared: &'d Declared<'a>) -> Self {
        let mut names = Names::default();
        names.read(declared.body);
        Self { declared, names }
    }

    fn parameter(&self, name: &str) -> Option<usize> {
        self.declared.params.iter().position(|p| p.name == name)
    }

    /// What a simple name stands for.
    fn name(&self, name: &str) -> Value {
        match self.parameter(name) {
            Some(index) if !self.names.assigned.contains(name) => Value::Parameter(index),
            Some(_) => Value::Unknown,
            None if self.names.locals.contains(name) => Value::Unknown,
            None => Value::Field(name.to_owned()),
        }
    }

    fn value(&self, expression: &SyntaxNode) -> Value {
        match expression.children.as_slice() {
            [only] if only.kind == "primary" => self.primary(only),
            [only] if only.kind == "methodCall" => self.overload(only),
            [new, creator] if token(new) == "new" => self.created(creator),
            [open, _, .., close, operand] if token(open) == "(" && token(close) == ")" => self.value(operand),
            [target, dot, member] if token(dot) == "." => self.member(target, member),
            _ => Value::Unknown,
        }
    }

    fn primary(&self, primary: &SyntaxNode) -> Value {
        match primary.children.as_slice() {
            [only] if only.kind == "identifier" => self.name(&text(only)),
            [only] if only.kind == "literal" => Value::Plain,
            [open, inner, _] if token(open) == "(" => self.value(inner),
            _ => Value::Unknown,
        }
    }

    /// `target.member`: a field reached from this object, or a method of a parameter or of this
    /// class.
    fn member(&self, target: &SyntaxNode, member: &SyntaxNode) -> Value {
        if member.kind == "methodCall" {
            return self.qualified_call(target, member);
        }
        if text(target) == "this" {
            return Value::Field(text(member));
        }
        match self.value(target) {
            field @ Value::Field(_) => field,
            _ => Value::Unknown,
        }
    }

    fn qualified_call(&self, target: &SyntaxNode, call: &SyntaxNode) -> Value {
        let simple = self.declared.owner.rsplit(['.', '$']).next().unwrap_or_default();
        let written = text(target);
        if written == simple || written == "this" {
            return self.overload(call);
        }
        match self.value(target) {
            Value::Parameter(_) => Value::Plain,
            _ => Value::Unknown,
        }
    }

    fn overload(&self, call: &SyntaxNode) -> Value {
        let own = name_of(self.declared.core);
        if call.children.first().map(text).as_deref() != Some(own.as_str()) {
            return Value::Unknown;
        }
        Value::Overload { args: self.arguments(call) }
    }

    fn created(&self, creator: &SyntaxNode) -> Value {
        if child(creator, "arrayCreatorRest").is_some() {
            return Value::Plain;
        }
        let rest = child(creator, "classCreatorRest").filter(|rest| child(rest, "classBody").is_none());
        let class = child(creator, "createdName").and_then(|name| self.class_named(name));
        match (class, rest) {
            (Some(class), Some(rest)) => Value::New { class, args: self.arguments(rest) },
            _ => Value::Unknown,
        }
    }

    fn class_named(&self, name: &SyntaxNode) -> Option<String> {
        let segments: Vec<String> = children(name, "identifier").into_iter().map(text).collect();
        let names: Vec<&str> = segments.iter().map(String::as_str).collect();
        self.declared.scope.resolve(self.declared.exists, &names)
    }

    fn arguments(&self, holder: &SyntaxNode) -> Vec<Arg> {
        let list = child(holder, "arguments").and_then(|a| child(a, "expressionList"));
        let each = list.map(|found| children(found, "expression")).unwrap_or_default();
        each.into_iter().map(|e| Arg { value: self.value(e), ty: self.type_of(e) }).collect()
    }

    fn type_of(&self, expression: &SyntaxNode) -> Option<JType> {
        match expression.children.as_slice() {
            [only] if only.kind == "primary" => self.primary_type(only),
            [new, creator] if token(new) == "new" && child(creator, "arrayCreatorRest").is_none() => {
                child(creator, "createdName").and_then(|name| self.class_named(name)).map(|n| JType::class(&n))
            }
            [open, ty, .., _] if token(open) == "(" && ty.kind == "typeType" => {
                Written { scope: self.declared.scope, exists: self.declared.exists }.ty(ty)
            }
            _ => None,
        }
    }

    fn primary_type(&self, primary: &SyntaxNode) -> Option<JType> {
        match primary.children.as_slice() {
            [only] if only.kind == "identifier" => {
                self.parameter(&text(only)).and_then(|at| self.declared.params[at].ty.clone())
            }
            [only] if only.kind == "literal" => literals::of(only)
                .map(|literal| literal.ty)
                .filter(|ty| matches!(ty, JType::Primitive(_)) || ty.erased_name() == STRING),
            _ => None,
        }
    }

    /// `this(..)` or `super(..)`.
    fn delegation(&self, expression: &SyntaxNode) -> Option<Value> {
        let call = child(expression, "methodCall").filter(|_| expression.children.len() == 1)?;
        let keyword = call.children.first().map(text)?;
        let to_super = match keyword.as_str() {
            "this" => false,
            "super" => true,
            _ => return None,
        };
        Some(Value::Delegate { to_super, args: self.arguments(call) })
    }

    /// The value of `field = value`, none for any other statement.
    fn assigned(&self, expression: &SyntaxNode) -> Option<Value> {
        let [target, operator, value] = expression.children.as_slice() else { return None };
        let field = matches!(self.value(target), Value::Field(_));
        (token(operator) == "=" && field).then(|| self.value(value))
    }
}
