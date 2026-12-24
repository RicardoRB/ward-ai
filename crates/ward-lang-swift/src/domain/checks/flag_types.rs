//! What the project says the type of an expression is, for `flag_callers`. A type is its name,
//! `[Name]` for an array and `->Name` for a function; an expression with no certain type has none.
//! `flag_members` reads the members of a type and `flag_names` what declares a name.
use super::flag_callers::{Index, enclosing_type, type_name};
use super::flag_parameter::declared_name;
use super::trees::{child, compact};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The names, calls and supertypes followed to reach a type, at most.
pub(super) const DEPTH: usize = 6;

/// The written form of a type: no colon, no `?` or `!`.
pub(super) fn written(node: &SyntaxNode) -> String {
    let text = compact(node);
    let text = text.trim_start_matches([':', '-', '>']).trim_end_matches(['?', '!']);
    text.find("->").map_or_else(|| text.to_owned(), |at| format!("->{}", text[at + 2..].trim_end_matches(['?', '!'])))
}

/// The one type all of `found` give, if every one gives it.
pub(super) fn agreed(found: &[Option<String>]) -> Option<String> {
    let first = found.first()?.clone()?;
    found.iter().all(|other| other.as_deref() == Some(first.as_str())).then_some(first)
}

/// The type a function declaration returns.
pub(super) fn result_of(function: &SyntaxNode, owner: Option<&str>) -> Option<String> {
    let result = child(child(function, "function_signature")?, "function_result")?;
    let named = written(result);
    if named == "Self" { owner.map(str::to_owned) } else { Some(named) }
}

impl<'a> Index<'a> {
    /// The type of `node`, read where the nodes `above` it stand.
    pub(super) fn type_of(&self, node: &'a SyntaxNode, above: &[&'a SyntaxNode], depth: usize) -> Option<String> {
        match node.kind.as_str() {
            "expression" => {
                let (value, marks) = node.children.split_last()?;
                let plain = marks.iter().all(|mark| matches!(mark.kind.as_str(), "try_operator" | "await_operator"));
                plain.then(|| self.type_of(value, above, depth))?
            }
            "prefix_expression" | "primary_expression" if node.children.len() == 1 => self.operand(&node.children[0], above, depth),
            "postfix_expression" => self.postfix(node, above, depth),
            _ => None,
        }
    }

    fn operand(&self, node: &'a SyntaxNode, above: &[&'a SyntaxNode], depth: usize) -> Option<String> {
        match node.kind.as_str() {
            "self_expression" if compact(node) == "self" => type_name(enclosing_type(above)?),
            "closure_expression" => Some(format!("->{}", self.closure_result(node, above, depth)?)),
            "declaration_identifier" => self.named(declared_name(node)?, above, depth),
            _ => self.type_of(node, above, depth),
        }
    }

    fn postfix(&self, node: &'a SyntaxNode, above: &[&'a SyntaxNode], depth: usize) -> Option<String> {
        match node.children.as_slice() {
            [only] => self.type_of(only, above, depth),
            [inner, mark] if matches!(compact(mark).as_str(), "?" | "!") => self.type_of(inner, above, depth),
            [callee, clause] if clause.kind == "function_call_argument_clause" => self.called_result(callee, above, depth),
            [receiver, dot, member] if dot.kind == "'.'" => {
                let owner = self.holder(receiver, above, depth)?;
                // The property may be created from itself, as in `let shared = Panel.shared`.
                self.property(&owner, declared_name(member)?, depth.checked_sub(1)?)
            }
            _ => None,
        }
    }

    /// The type `receiver` names, or the type of its value.
    pub(super) fn holder(&self, receiver: &'a SyntaxNode, above: &[&'a SyntaxNode], depth: usize) -> Option<String> {
        self.type_name_of(receiver).or_else(|| self.type_of(receiver, above, depth))
    }

    /// The type of the project that `receiver` is the name of.
    pub(super) fn type_name_of(&self, receiver: &SyntaxNode) -> Option<String> {
        let [primary] = receiver.children.as_slice() else { return None };
        declared_name(primary).filter(|name| self.types.contains_key(*name)).map(str::to_owned)
    }

    /// The type that a call of `callee` gives.
    fn called_result(&self, callee: &'a SyntaxNode, above: &[&'a SyntaxNode], depth: usize) -> Option<String> {
        if let [receiver, dot, member] = callee.children.as_slice()
            && dot.kind == "'.'"
        {
            let owner = self.holder(receiver, above, depth)?;
            let name = declared_name(member)?;
            return if name == "init" { Some(owner) } else { self.method_result(&owner, name, depth) };
        }
        let name = match callee.children.as_slice() {
            [primary] => declared_name(primary).filter(|_| primary.children.first().is_some_and(|part| part.kind == "declaration_identifier")),
            _ => None,
        };
        if let Some(name) = name.filter(|name| self.types.contains_key(*name)) {
            return Some(name.to_owned());
        }
        if let Some(value) = self.type_of(callee, above, depth) {
            return value.strip_prefix("->").map(str::to_owned);
        }
        self.function_result(name?, above, depth)
    }

    /// The type of a closure of one statement: its written result, else that of the expression.
    fn closure_result(&self, closure: &'a SyntaxNode, above: &[&'a SyntaxNode], depth: usize) -> Option<String> {
        if let Some(result) = child(closure, "closure_signature").and_then(|signature| child(signature, "function_result")) {
            return Some(written(result));
        }
        let list = child(child(closure, "statements")?, "statements_impl")?;
        if child(list, "statements_impl").is_some() {
            return None;
        }
        self.type_of(child(child(list, "statement")?, "expression")?, above, depth)
    }
}
