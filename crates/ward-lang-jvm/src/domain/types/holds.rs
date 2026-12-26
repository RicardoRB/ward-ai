//! What the result of a method, or the object a constructor builds, holds, as far as its body
//! alone shows it. Names of classes are resolved in the scope of the declaration; calls are left
//! to be picked by overload when a use asks ([`super::held`]). A body that shows nothing of the
//! kind has no summary.
use super::jtype::{JType, STRING};
use super::literals;
use super::members::Variable;
use super::scope::{Exists, TypeScope};
use super::syntax::{child, children, text, token};
use super::written::Written;
use std::collections::{HashMap, HashSet};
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
    /// A field, or a value reached from one: a name that is no parameter or local of the body is
    /// held by the object, its class or its outer object, whether or not its type resolves.
    Field,
    /// `new class(args)`.
    New { class: String, args: Vec<Arg> },
    /// `this(args)`, or `super(args)`.
    Delegate { to_super: bool, args: Vec<Arg> },
    /// A call of a method of the same class, such as another overload.
    Call { name: String, args: Vec<Arg> },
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
    pub body: &'a SyntaxNode,
    pub params: &'a [Variable],
    pub scope: &'a TypeScope,
    pub exists: Exists<'a>,
    pub owner: &'a str,
}

impl Declared<'_> {
    fn parameter(&self, name: &str) -> Option<usize> {
        self.params.iter().position(|p| p.name == name)
    }

    fn class_named(&self, name: &SyntaxNode) -> Option<String> {
        let segments: Vec<String> = children(name, "identifier").into_iter().map(text).collect();
        let names: Vec<&str> = segments.iter().map(String::as_str).collect();
        self.scope.resolve(self.exists, &names)
    }

    fn type_of(&self, expression: &SyntaxNode) -> Option<JType> {
        match expression.children.as_slice() {
            [only] if only.kind == "primary" => self.primary_type(only),
            [new, creator] if token(new) == "new" && child(creator, "arrayCreatorRest").is_none() => {
                child(creator, "createdName").and_then(|name| self.class_named(name)).map(|n| JType::class(&n))
            }
            [open, ty, .., _] if token(open) == "(" && ty.kind == "typeType" => {
                Written { scope: self.scope, exists: self.exists }.ty(ty)
            }
            _ => None,
        }
    }

    fn primary_type(&self, primary: &SyntaxNode) -> Option<JType> {
        match primary.children.as_slice() {
            [only] if only.kind == "identifier" => {
                self.parameter(&text(only)).and_then(|at| self.params[at].ty.clone())
            }
            [only] if only.kind == "literal" => literals::of(only)
                .map(|literal| literal.ty)
                .filter(|ty| matches!(ty, JType::Primitive(_)) || ty.erased_name() == STRING),
            _ => None,
        }
    }
}

/// The summary of a method that returns `returns`, or of a constructor when there is none.
pub(super) fn summary(declared: &Declared<'_>, returns: Option<&JType>) -> Option<Summary> {
    match returns {
        None => constructed(declared),
        Some(JType::Primitive(_)) => None,
        Some(_) => returned(declared),
    }
}

/// The summary of a constructor.
fn constructed(declared: &Declared<'_>) -> Option<Summary> {
    let reader = Reader::new(declared);
    let statements: Vec<&SyntaxNode> = children(declared.body, "blockStatement")
        .into_iter()
        .map(|each| statement_expression(each))
        .collect::<Option<_>>()?;
    if let [only] = statements.as_slice()
        && let Some(delegated) = delegation(&reader, only)
    {
        return Some(Summary::Returns(vec![delegated]));
    }
    let values: Vec<Value> = statements.iter().map(|each| assigned(&reader, each)).collect::<Option<_>>()?;
    (!values.is_empty() && !values.contains(&Value::Unknown)).then_some(Summary::Assigns(values))
}

/// The summary of a method that returns a value.
fn returned(declared: &Declared<'_>) -> Option<Summary> {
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

/// How many locals that are given each other are followed.
const LOCALS: usize = 3;

/// The names a body declares and those it assigns, with the values each is given and the places
/// each is stored in.
#[derive(Default)]
struct Names<'a> {
    locals: HashSet<String>,
    assigned: HashSet<String>,
    values: HashMap<String, Vec<&'a SyntaxNode>>,
    stores: HashMap<String, Vec<&'a SyntaxNode>>,
}

impl<'a> Names<'a> {
    fn read(&mut self, node: &'a SyntaxNode) {
        match node.kind.as_str() {
            "variableDeclaratorId" => self.locals.extend(child(node, "identifier").map(text)),
            "localVariableDeclaration" | "resource" => self.declaration(node),
            "variableDeclarator" => self.declarator(node),
            "expression" if is_assignment(node) => self.assignment(node),
            _ => {}
        }
        node.children.iter().filter(|c| c.kind != "classBody").for_each(|c| self.read(c));
    }

    /// `var name = value`; other declarations are read by their declarators.
    fn declaration(&mut self, node: &'a SyntaxNode) {
        let Some(name) = child(node, "identifier").map(text) else { return };
        self.values.entry(name.clone()).or_default().extend(child(node, "expression"));
        self.locals.insert(name);
    }

    fn declarator(&mut self, node: &'a SyntaxNode) {
        let name = child(node, "variableDeclaratorId").and_then(|id| child(id, "identifier"));
        let value = child(node, "variableInitializer").and_then(|init| child(init, "expression"));
        if let (Some(name), Some(value)) = (name, value) {
            self.values.entry(text(name)).or_default().push(value);
        }
    }

    fn assignment(&mut self, node: &'a SyntaxNode) {
        let [target, _, value] = node.children.as_slice() else { return };
        self.assigned.insert(text(target));
        self.values.entry(text(target)).or_default().push(value);
        self.stores.entry(text(value)).or_default().push(target);
    }
}

fn is_assignment(expression: &SyntaxNode) -> bool {
    matches!(expression.children.as_slice(), [_, operator, _] if token(operator) == "=")
}

/// Reads the values of one body.
struct Reader<'a, 'd> {
    declared: &'d Declared<'a>,
    names: Names<'a>,
    /// How many more locals may be followed.
    depth: std::cell::Cell<usize>,
}

impl<'a, 'd> Reader<'a, 'd> {
    fn new(declared: &'d Declared<'a>) -> Self {
        let mut names = Names::default();
        names.read(declared.body);
        Self { declared, names, depth: std::cell::Cell::new(LOCALS) }
    }

    /// What a simple name stands for.
    fn name(&self, name: &str) -> Value {
        match self.declared.parameter(name) {
            Some(index) if !self.names.assigned.contains(name) => Value::Parameter(index),
            Some(_) => Value::Unknown,
            None if self.names.locals.contains(name) => self.kept(name),
            None => Value::Field,
        }
    }

    /// A local that is only ever given what the object keeps: a field, or a new object that is
    /// stored in one.
    fn kept(&self, name: &str) -> Value {
        let Some(left) = self.depth.get().checked_sub(1) else { return Value::Unknown };
        self.depth.set(left);
        let found = kept_in(self, name);
        self.depth.set(left + 1);
        found
    }

    fn is_field(&self, expression: &SyntaxNode) -> bool {
        self.value(expression) == Value::Field
    }

    fn value(&self, expression: &SyntaxNode) -> Value {
        match expression.children.as_slice() {
            [only] if only.kind == "primary" => self.primary(only),
            [only] if only.kind == "methodCall" => self.own_call(only),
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
            return qualified_call(self, target, member);
        }
        if text(target) == "this" {
            return Value::Field;
        }
        match self.value(target) {
            Value::Field => Value::Field,
            _ => Value::Unknown,
        }
    }

    fn own_call(&self, call: &SyntaxNode) -> Value {
        match call.children.first().filter(|c| c.kind == "identifier") {
            Some(name) => Value::Call { name: text(name), args: self.arguments(call) },
            None => Value::Unknown,
        }
    }

    fn created(&self, creator: &SyntaxNode) -> Value {
        if child(creator, "arrayCreatorRest").is_some() {
            return Value::Plain;
        }
        let rest = child(creator, "classCreatorRest").filter(|rest| child(rest, "classBody").is_none());
        let class = child(creator, "createdName").and_then(|name| self.declared.class_named(name));
        match (class, rest) {
            (Some(class), Some(rest)) => Value::New { class, args: self.arguments(rest) },
            _ => Value::Unknown,
        }
    }

    fn arguments(&self, holder: &SyntaxNode) -> Vec<Arg> {
        let list = child(holder, "arguments").and_then(|a| child(a, "expressionList"));
        let each = list.map(|found| children(found, "expression")).unwrap_or_default();
        each.into_iter().map(|e| Arg { value: self.value(e), ty: self.declared.type_of(e) }).collect()
    }
}

/// `target.method()`: a call of this class's own method, or of one of a parameter.
fn qualified_call(reader: &Reader<'_, '_>, target: &SyntaxNode, call: &SyntaxNode) -> Value {
    let simple = reader.declared.owner.rsplit(['.', '$']).next().unwrap_or_default();
    let written = text(target);
    if written == simple || written == "this" {
        return reader.own_call(call);
    }
    match reader.value(target) {
        Value::Parameter(_) => Value::Plain,
        _ => Value::Unknown,
    }
}

/// What the local keeps, over every value it is given.
fn kept_in(reader: &Reader<'_, '_>, name: &str) -> Value {
    let stored = reader.names.stores.get(name).into_iter().flatten().any(|target| reader.is_field(target));
    let mut kept = Value::Unknown;
    for &given in reader.names.values.get(name).into_iter().flatten() {
        if is_null(given) {
            continue;
        }
        let held = reader.is_field(given) || stored && matches!(reader.value(given), Value::New { .. });
        if !held {
            return Value::Unknown;
        }
        kept = Value::Field;
    }
    kept
}

/// `this(..)` or `super(..)`.
fn delegation(reader: &Reader<'_, '_>, expression: &SyntaxNode) -> Option<Value> {
    let call = child(expression, "methodCall").filter(|_| expression.children.len() == 1)?;
    let keyword = call.children.first().map(text)?;
    let to_super = match keyword.as_str() {
        "this" => false,
        "super" => true,
        _ => return None,
    };
    Some(Value::Delegate { to_super, args: reader.arguments(call) })
}

/// The value of `field = value`, none for any other statement.
fn assigned(reader: &Reader<'_, '_>, expression: &SyntaxNode) -> Option<Value> {
    let [target, operator, value] = expression.children.as_slice() else { return None };
    (token(operator) == "=" && reader.is_field(target)).then(|| reader.value(value))
}
