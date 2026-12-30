//! The type of an expression, as 0.12.x `ExprTyper`, `OperatorTypes`, `LiteralTypes` and
//! `MemberTypes` compute it; a type that would need full checking is unknown.

mod any;
mod chains;
mod calls;
mod compare;
mod completion;
mod decorators;
mod declared;
mod filter;
mod functions;
mod names;
mod narrowing;
mod reassigned;
mod tests_over;
mod values;

pub use calls::Call;

use super::exprs::{self, IDENTIFIER_NAME, SINGLE, member_name, token};
use super::instantiate::{Subst, apply};
use super::literals::{self, BOOLEAN, NUMBER, STRING, widen};
use super::members::{Found, Members};
use super::model::{Member, TsType};
use super::operators::{binary, join, non_null};
use super::parse::parse;
use super::program::Lookup;
use super::tree::{child, children, has_token, leaves, parts, text, unquote};
use super::unit::{UnitModel, id};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use chains::Stops;
use std::sync::Arc;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The children of a conditional expression: the test, `?`, the first value, `:` and the second value.
const CONDITIONAL_PARTS: usize = 5;

/// The children of a binary expression: the left side, the operator and the right side.
const BINARY_PARTS: usize = 3;

const FUNCTION_KINDS: [&str; 3] = ["anonymousFunction", "arrowFunctionDeclaration", "functionDeclaration"];
const UNARY: [&str; 5] = ["-", "+", "~", "++", "--"];

/// Types the expressions of one unit, remembering each node's type.
pub struct Typer<'t> {
    pub model: &'t UnitModel<'t>,
    members: &'t Members,
    memo: RefCell<HashMap<usize, TsType>>,
    calls: RefCell<HashMap<usize, Option<Call>>>,
    constructs: RefCell<HashMap<usize, Option<Call>>>,
    inferring: RefCell<HashSet<usize>>,
    contextual: RefCell<HashMap<usize, TsType>>,
    /// An element read by index may be `undefined`.
    unchecked_index: bool,
}

impl<'t> Typer<'t> {
    pub fn new(model: &'t UnitModel<'t>, members: &'t Members, unchecked_index: bool) -> Self {
        Self {
            model,
            members,
            memo: RefCell::default(),
            calls: RefCell::default(),
            constructs: RefCell::default(),
            inferring: RefCell::default(),
            contextual: RefCell::default(),
            unchecked_index,
        }
    }

    /// The scope of the unit's module.
    pub fn scope(&self) -> Lookup {
        Lookup::Module(Arc::clone(&self.model.module))
    }

    /// `ty` with its names bound to the unit's module.
    pub fn bind(&self, ty: &TsType) -> TsType {
        apply(ty, &Subst::new(), Some(&self.scope()))
    }

    pub fn find_member(&self, receiver: &TsType, name: &str) -> Option<Found> {
        self.members.find(receiver, name)
    }

    /// The type of `node`.
    pub fn type_of(&self, node: &'t SyntaxNode) -> TsType {
        if let Some(known) = self.memo.borrow().get(&id(node)) {
            return known.clone();
        }
        self.memo.borrow_mut().insert(id(node), TsType::Unknown);
        let computed = self.compute(node);
        self.memo.borrow_mut().insert(id(node), computed.clone());
        computed
    }

    fn compute(&self, node: &'t SyntaxNode) -> TsType {
        let kind = node.kind.as_str();
        if FUNCTION_KINDS.contains(&kind) {
            return self.function_type(node);
        }
        match kind {
            "expressionSequence" => children(node, SINGLE).last().map_or(TsType::Unknown, |last| self.type_of(last)),
            "literal" => literals::of(node).unwrap_or(TsType::Unknown),
            IDENTIFIER_NAME | "identifier" => self.identifier(node),
            "arrayLiteral" => self.array_literal(node),
            "objectLiteral" => self.object_literal(node),
            SINGLE => self.single(node),
            "argument" => self.type_of(exprs::argument_value(node)),
            _ if token(node) == "this" => self.this_type(node),
            _ => TsType::Unknown,
        }
    }

    fn single(&self, node: &'t SyntaxNode) -> TsType {
        let found = parts(node);
        if found.is_empty() {
            return TsType::Unknown;
        }
        if found.len() == 1 {
            return self.type_of(found[0]);
        }
        let first = token(found[0]);
        match first.as_str() {
            "new" => self.constructed(node).map_or(TsType::Unknown, |call| call.returns),
            "await" => awaited(self.type_of(found[1])),
            "(" => self.type_of(found[1]),
            _ => self.prefix(&first, &found).unwrap_or_else(|| self.infix(node, &found)),
        }
    }
}

/// Operators and casts.
impl<'t> Typer<'t> {
    fn infix(&self, node: &'t SyntaxNode, found: &[&'t SyntaxNode]) -> TsType {
        if found[0].kind == IDENTIFIER_NAME {
            return self.leading_cast(found);
        }
        if calls::is_call(found) {
            return self.call(node).map_or(TsType::Unknown, |call| call.returns);
        }
        if member_name(found).is_some() { self.member(found) } else { self.operator(found) }
    }

    fn prefix(&self, first: &str, found: &[&'t SyntaxNode]) -> Option<TsType> {
        let known = match first {
            "typeof" => Some(STRING),
            "void" => Some("undefined"),
            "!" | "delete" => Some(BOOLEAN),
            _ => None,
        };
        if let Some(known) = known {
            return Some(TsType::named(known));
        }
        UNARY.contains(&first).then(|| self.unary(first, found[1]))
    }

    fn unary(&self, operator: &str, operand: &'t SyntaxNode) -> TsType {
        let ty = self.type_of(operand);
        if operator == "-" && matches!(&ty, TsType::Named(name, _, _) if super::literals::starts_number(name)) {
            return TsType::named(format!("-{}", ty.print()));
        }
        if operator == "~" && ty.print() == "bigint" { ty } else { TsType::named(NUMBER) }
    }

    fn leading_cast(&self, found: &[&'t SyntaxNode]) -> TsType {
        let rest = if found.len() == 2 { parts(found[1]) } else { Vec::new() };
        if rest.len() == 2 && text(rest[0]) == "as" { self.cast_to(rest[1]) } else { TsType::Unknown }
    }

    fn cast_to(&self, target: &SyntaxNode) -> TsType {
        self.bind(&parse(leaves(target)))
    }

    fn operator(&self, found: &[&'t SyntaxNode]) -> TsType {
        let left = found[0];
        let operator = found.get(1).map(|part| token(part)).unwrap_or_default();
        match operator.as_str() {
            "[" => self.element(found),
            "!" => non_null(self.type_of(left)),
            "as" => {
                let target = found[found.len() - 1];
                if text(target) == "const" { self.type_of(left) } else { self.cast_to(target) }
            }
            "?" => {
                if found.len() == CONDITIONAL_PARTS { join(self.type_of(found[2]), self.type_of(found[4])) } else { TsType::Unknown }
            }
            "=" => self.type_of(found[found.len() - 1]),
            "++" | "--" => TsType::named(NUMBER),
            _ if found.len() == BINARY_PARTS => binary(&operator, self.type_of(left), self.type_of(found[2])),
            _ => TsType::Unknown,
        }
    }
}

/// Members and literals.
impl<'t> Typer<'t> {
    fn member(&self, found: &[&'t SyntaxNode]) -> TsType {
        let Some(name) = member_name(found) else {
            return TsType::Unknown;
        };
        let receiver = self.type_of(found[0]);
        let optional = exprs::is_optional(found);
        let stops = self.stops(found);
        if stops == Stops::Unsure {
            return TsType::Unknown;
        }
        let Some(member) = self.find_member(&if optional { non_null(receiver) } else { receiver }, &name) else {
            return TsType::Unknown;
        };
        // an optional property may be missing, so its value is also `undefined`
        let may_be_missing = member.member.has(Member::OPTIONAL);
        let ty = member.sigs.first().map_or(member.ty, |sig| TsType::Fn(Box::new(sig.clone())));
        // `any` that may be missing is `any`
        if (stops == Stops::May || may_be_missing) && ty.is_known() && ty.name() != Some("any") { TsType::Union(vec![ty, TsType::named("undefined")]) } else { ty }
    }

    fn element(&self, found: &[&'t SyntaxNode]) -> TsType {
        match widen(self.type_of(found[0])) {
            TsType::Arr(element) => self.indexed(*element),
            TsType::Tuple(elements) => {
                let index = found.get(2).map(|part| text(part)).unwrap_or_default();
                let inside = index.chars().all(|c| c.is_ascii_digit()) && index.parse::<usize>().is_ok_and(|at| at < elements.len());
                if inside { elements[index.parse::<usize>().unwrap_or(0)].clone() } else { TsType::Unknown }
            }
            obj @ TsType::Obj(_) => self.find_member(&obj, "[]").map_or(TsType::Unknown, |found| self.indexed(found.ty)),
            TsType::Named(name, _, _) if name == "string" => self.indexed(TsType::named(STRING)),
            _ => TsType::Unknown,
        }
    }

    /// The type of an element read by an index that may be outside the value.
    fn indexed(&self, element: TsType) -> TsType {
        // `any` and `unknown` already include `undefined`
        let includes_it = matches!(element.name(), Some("any" | "unknown"));
        if self.unchecked_index && element.is_known() && !includes_it { TsType::Union(vec![element, TsType::named("undefined")]) } else { element }
    }

    fn array_literal(&self, node: &'t SyntaxNode) -> TsType {
        let Some(list) = child(node, "elementList") else {
            return TsType::Unknown;
        };
        let mut types: Vec<TsType> = Vec::new();
        for element in children(list, "arrayElement") {
            let value = child(element, SINGLE);
            let ty = match value {
                Some(value) if !has_token(element, "...") => widen(self.type_of(value)),
                _ => TsType::Unknown,
            };
            if !ty.is_known() {
                return TsType::Unknown;
            }
            if !types.iter().any(|seen| seen.print() == ty.print()) {
                types.push(ty);
            }
        }
        match types.len() {
            0 => TsType::Unknown,
            1 => TsType::array_of(types.remove(0)),
            _ => TsType::array_of(TsType::Union(types)),
        }
    }

    fn object_literal(&self, node: &'t SyntaxNode) -> TsType {
        let mut found = Vec::new();
        for property in children(node, "propertyAssignment") {
            let (Some(name), Some(value), true) = (child(property, "propertyName"), child(property, SINGLE), has_token(property, ":")) else {
                return TsType::Unknown;
            };
            let ty = widen(self.type_of(value));
            if !ty.is_known() {
                return TsType::Unknown;
            }
            found.push(Member::new(unquote(&text(name)), ty, Vec::new(), 0, Vec::new()));
        }
        TsType::Obj(found)
    }
}

/// The type a promise resolves to, or `ty` itself.
pub fn awaited(ty: TsType) -> TsType {
    match ty {
        TsType::Named(name, mut args, _) if args.len() == 1 && (name == "Promise" || name == "PromiseLike") => args.remove(0),
        other => other,
    }
}
