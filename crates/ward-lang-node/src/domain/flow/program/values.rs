//! The values an expression may hold, as 0.12.x's `NodeProgramValues`, `NodeProgramOperators` and
//! `NodeProgramElements` read them: the literals, numbers and calls that reach it through names,
//! parameters, members, index reads and loops. `None` means the analysis cannot tell.

use super::super::syntax::{first_identifier, unwrap};
use super::super::values::{numeric_member, numeric_operator, unary_or_call};
use super::bindings;
use super::files::FileId;
use super::shapes::{self, Call, Held, Member, PROPERTY, SINGLE};
use super::{Program, Term, Terms};
use crate::domain::syntax::{parts, text};
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::{BindingFlag, BindingKind};

const MAX_DEPTH: usize = 24;
const ELEMENT_METHODS: [&str; 3] = ["find", "findLast", "at"];
const INHERITED: [&str; 12] = [
    "constructor",
    "toString",
    "valueOf",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toLocaleString",
    "__proto__",
    "__defineGetter__",
    "__defineSetter__",
    "__lookupGetter__",
    "__lookupSetter__",
];

/// One reading of the values: the bindings being resolved, and how often one was met again.
pub(super) struct Values<'p, 'a> {
    pub(super) program: &'p Program<'a>,
    active: RefCell<HashSet<String>>,
    reentries: Cell<usize>,
}

impl<'p, 'a> Values<'p, 'a> {
    pub(super) fn new(program: &'p Program<'a>) -> Self {
        Self {
            program,
            active: RefCell::new(HashSet::new()),
            reentries: Cell::new(0),
        }
    }

    /// How often a binding was met while it was being resolved; its values are then partial.
    pub(super) fn reentries(&self) -> usize {
        self.reentries.get()
    }

    /// The terms of the values that `node` may hold in `file`.
    pub(super) fn of<'x>(&self, file: FileId, node: &'x SyntaxNode, depth: usize) -> Terms<'x>
    where
        'a: 'x,
    {
        let expression = unwrap(node);
        if depth > MAX_DEPTH || !self.program.spend() {
            return None;
        }
        if expression.kind == PROPERTY {
            return self.property(file, expression, depth);
        }
        if expression.kind != SINGLE {
            return None;
        }
        let inner = parts(expression);
        match inner.len() {
            1 => self.single(file, expression, inner[0], depth),
            2 => self.two_parts(file, expression, &inner, depth),
            3 => self.three_parts(file, expression, &inner, depth),
            5 => self.union(file, depth, inner[2], inner[4]),
            _ => self.index(file, expression, depth),
        }
    }

    /// The values of the binding a name token resolves to.
    pub(super) fn resolve<'x>(&self, file: FileId, token: &SyntaxNode, depth: usize) -> Terms<'x>
    where
        'a: 'x,
    {
        let files = &self.program.files;
        let binding = files.binding_of(file, token)?;
        if files.open(file) || binding.has(BindingFlag::TypeOnly) || !self.program.sealed(file, &binding) {
            return None;
        }
        let key = format!("{}@{}", files.path(file), binding.declaration.start_offset());
        if !self.active.borrow_mut().insert(key.clone()) {
            self.reentries.set(self.reentries.get() + 1);
            return Some(Vec::new());
        }
        let found = match binding.kind {
            BindingKind::Variable | BindingKind::Constant => bindings::variable(self, file, &binding, depth),
            BindingKind::Parameter => bindings::parameter(self, file, &binding, depth),
            BindingKind::Import => bindings::imported(self, file, &binding, depth),
            _ => None,
        };
        self.active.borrow_mut().remove(&key);
        found
    }

    /// The values of either of two expressions; both are read, as 0.12.x does.
    fn union<'x>(&self, file: FileId, depth: usize, first: &'x SyntaxNode, second: &'x SyntaxNode) -> Terms<'x>
    where
        'a: 'x,
    {
        let left = self.of(file, first, depth + 1);
        let right = self.of(file, second, depth + 1);
        let mut all = left?;
        all.extend(right?);
        Some(all)
    }
}

/// Reading the shape of an expression.
impl<'p, 'a> Values<'p, 'a> {
    fn single<'x>(&self, file: FileId, expression: &'x SyntaxNode, part: &SyntaxNode, depth: usize) -> Terms<'x>
    where
        'a: 'x,
    {
        match part.kind.as_str() {
            "literal" | "arrayLiteral" | "objectLiteral" | "anonymousFunction" => Some(vec![Term { file, expression }]),
            "identifierName" => shapes::name(expression).and_then(|token| self.resolve(file, token, depth)),
            _ => None,
        }
    }

    fn two_parts<'x>(&self, file: FileId, expression: &'x SyntaxNode, inner: &[&'x SyntaxNode], depth: usize) -> Terms<'x>
    where
        'a: 'x,
    {
        if let Some(call) = shapes::call(expression) {
            return self.call(file, expression, &call, depth);
        }
        if text(inner[0]) == "await" {
            return self.of(file, inner[1], depth + 1);
        }
        if text(inner[1]) == "!" {
            return self.of(file, inner[0], depth + 1);
        }
        unary_or_call(inner).then(|| vec![Term { file, expression }])
    }

    fn three_parts<'x>(&self, file: FileId, expression: &'x SyntaxNode, inner: &[&'x SyntaxNode], depth: usize) -> Terms<'x>
    where
        'a: 'x,
    {
        if let Some(member) = shapes::member(expression) {
            return self.member(file, expression, &member, depth);
        }
        let operator = text(inner[1]);
        match operator.as_str() {
            "??" | "||" | "&&" => self.union(file, depth, inner[0], inner[2]),
            "as" | "satisfies" => self.of(file, inner[0], depth + 1),
            other => (other == "+" || numeric_operator(other)).then(|| vec![Term { file, expression }]),
        }
    }

    fn member<'x>(&self, file: FileId, expression: &'x SyntaxNode, member: &Member<'x>, depth: usize) -> Terms<'x>
    where
        'a: 'x,
    {
        if numeric_member(&member.name) {
            return Some(vec![Term { file, expression }]);
        }
        self.properties(file, member, depth)
            .and_then(|found| self.flatten(found, depth))
    }

    fn index<'x>(&self, file: FileId, expression: &'x SyntaxNode, depth: usize) -> Terms<'x>
    where
        'a: 'x,
    {
        shapes::indexed(expression).and_then(|object| self.elements(file, object, depth))
    }
}

/// Properties, elements and calls.
impl<'p, 'a> Values<'p, 'a> {
    /// The expressions that the property of a member read holds in each object it may read.
    pub(super) fn properties<'x>(&self, file: FileId, member: &Member<'x>, depth: usize) -> Terms<'x>
    where
        'a: 'x,
    {
        let objects = self.of(file, member.object, depth + 1)?;
        let mut found = Vec::new();
        for object in objects {
            match shapes::property(&object, &member.name)? {
                Held::Value(expression) => found.push(Term {
                    file: object.file,
                    expression,
                }),
                Held::Absent if INHERITED.contains(&member.name.as_str()) => return None,
                Held::Absent => {}
            }
        }
        Some(found)
    }

    fn flatten<'x>(&self, found: Vec<Term<'x>>, depth: usize) -> Terms<'x>
    where
        'a: 'x,
    {
        let mut all = Vec::new();
        for term in found {
            all.extend(self.of(term.file, term.expression, depth + 1)?);
        }
        Some(all)
    }

    /// The values of the elements of the arrays that `array` may hold.
    pub(super) fn elements<'x>(&self, file: FileId, array: &'x SyntaxNode, depth: usize) -> Terms<'x>
    where
        'a: 'x,
    {
        let arrays = self.of(file, array, depth + 1)?;
        let mut found = Vec::new();
        for term in arrays {
            let inner = parts(term.expression);
            if inner.len() != 1 || inner[0].kind != "arrayLiteral" {
                return None;
            }
            for item in shapes::elements(inner[0])? {
                found.push(Term {
                    file: term.file,
                    expression: item,
                });
            }
        }
        self.flatten(found, depth)
    }

    fn call<'x>(&self, file: FileId, expression: &'x SyntaxNode, call: &Call<'x>, depth: usize) -> Terms<'x>
    where
        'a: 'x,
    {
        if bindings::pure(&self.program.files, file, call) {
            return Some(vec![Term { file, expression }]);
        }
        let method = shapes::member(call.callee)?;
        if !ELEMENT_METHODS.contains(&method.name.as_str()) {
            return None;
        }
        if self.program.callback_sealed(file, call) {
            self.elements(file, method.object, depth)
        } else {
            None
        }
    }

    fn property<'x>(&self, file: FileId, property: &'x SyntaxNode, depth: usize) -> Terms<'x>
    where
        'a: 'x,
    {
        let inner = parts(property);
        if inner.len() == 1 && inner[0].kind == "identifierOrKeyWord" {
            return first_identifier(inner[0]).and_then(|token| self.resolve(file, token, depth));
        }
        Some(vec![Term {
            file,
            expression: property,
        }])
    }
}
