//! What the project says the type of an expression is, for `flag_callers`. A type is its name,
//! `[Name]` for an array and `->Name` for a function; an expression with no certain type has none.
use super::flag_callers::{Declared, Index, enclosing_type, type_name};
use super::flag_parameter::declared_name;
use super::trees::{child, children, compact, descendants, token};
use ward_analysis_api::domain::ir::SyntaxNode;

const SCOPES: [&str; 2] = ["function_declaration", "initializer_declaration"];
/// The nodes between an identifier and the parameter or binding that declares it, at most.
const DECLARATION_DEPTH: usize = 4;
/// The names, calls and supertypes followed to reach a type, at most.
pub(super) const DEPTH: usize = 6;
/// The sequence methods that hand each element of an array to their closure.
const PER_ELEMENT: [&str; 6] = ["forEach", "map", "flatMap", "compactMap", "filter", "contains"];

/// The written form of a type: no colon, no `?` or `!`.
fn written(node: &SyntaxNode) -> String {
    let text = compact(node);
    let text = text.trim_start_matches([':', '-', '>']).trim_end_matches(['?', '!']);
    text.find("->").map_or_else(|| text.to_owned(), |at| format!("->{}", text[at + 2..].trim_end_matches(['?', '!'])))
}

/// The one type all of `found` give, if every one gives it.
fn agreed(found: Vec<Option<String>>) -> Option<String> {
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
                self.property(&owner, declared_name(member)?, depth)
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

    /// The result of the method of the enclosing type, else of the global function, called `name`.
    fn function_result(&self, name: &str, above: &[&SyntaxNode], depth: usize) -> Option<String> {
        if let Some(owner) = enclosing_type(above).and_then(type_name)
            && !self.methods(&owner, name, depth).is_empty()
        {
            return self.method_result(&owner, name, depth);
        }
        agreed(self.named_functions(name).filter(|declared| declared.owner.is_none()).map(|declared| declared.result.clone()).collect())
    }

    fn method_result(&self, owner: &str, name: &str, depth: usize) -> Option<String> {
        agreed(self.methods(owner, name, depth).iter().map(|declared| declared.result.clone()).collect())
    }

    /// The declarations of method `name` that a value of type `owner` runs: its own, else those
    /// of the nearest types it inherits from. None for a type declared twice.
    pub(super) fn methods(&self, owner: &str, name: &str, depth: usize) -> Vec<&Declared<'a>> {
        if self.declarations.get(owner).is_some_and(|count| *count > 1) {
            return Vec::new();
        }
        let own: Vec<&Declared<'a>> = self.named_functions(name).filter(|declared| declared.owner.as_deref() == Some(owner)).collect();
        let Some(depth) = depth.checked_sub(1).filter(|_| own.is_empty()) else { return own };
        let mut inherited: Vec<&Declared<'a>> = self.supertypes(owner).flat_map(|parent| self.methods(&parent, name, depth)).collect();
        inherited.dedup_by(|a, b| std::ptr::eq(*a, *b));
        inherited
    }

    /// The types that `owner` or one of its extensions lists after its name.
    pub(super) fn supertypes(&self, owner: &str) -> impl Iterator<Item = String> {
        self.types
            .get(owner)
            .into_iter()
            .flatten()
            .filter_map(|node| child(node, "type_inheritance_clause"))
            .flat_map(|clause| descendants(clause, "type_inheritance_item"))
            .filter_map(|item| descendants(item, "type_name").first().and_then(|name| declared_name(name)).map(str::to_owned))
    }

    /// The type of the property `name` of `owner` or of a type it inherits from.
    fn property(&self, owner: &str, name: &str, depth: usize) -> Option<String> {
        let mut found = Vec::new();
        for node in self.types.get(owner)? {
            let body = node.children.iter().find(|part| part.kind.ends_with("_body"));
            for member in body.into_iter().flat_map(|body| body.children.iter()) {
                for declaration in children(member, "declaration") {
                    self.bindings(declaration, name, &[node], depth, &mut Vec::new(), &mut found);
                }
            }
        }
        if !found.is_empty() {
            return agreed(found);
        }
        let depth = depth.checked_sub(1)?;
        agreed(self.supertypes(owner).filter_map(|parent| self.property(&parent, name, depth).map(Some)).collect())
    }

    /// The type of the plain name `name`: what the calling function declares, else the property of
    /// its type, else the global constant or variable.
    fn named(&self, name: &str, above: &[&'a SyntaxNode], depth: usize) -> Option<String> {
        // A name may be declared by way of itself: only following one counts.
        let depth = depth.checked_sub(1)?;
        if name == "$0" {
            return self.element(above, depth);
        }
        let mut found = Vec::new();
        if let Some(scope) = above.iter().rev().find(|node| SCOPES.contains(&node.kind.as_str())) {
            self.bindings(scope, name, above, depth, &mut Vec::new(), &mut found);
        }
        if !found.is_empty() {
            return agreed(found);
        }
        if let Some(owner) = enclosing_type(above).and_then(type_name)
            && let Some(of_property) = self.property(&owner, name, depth)
        {
            return Some(of_property);
        }
        for global in &self.globals {
            self.bindings(global, name, &[], depth, &mut Vec::new(), &mut found);
        }
        agreed(found)
    }

    /// The element type of the array whose per-element method takes the closure that holds `above`.
    fn element(&self, above: &[&'a SyntaxNode], depth: usize) -> Option<String> {
        let at = above.iter().rposition(|node| node.kind == "closure_expression")?;
        let call = above[..at].iter().rev().find(|node| node.kind == "postfix_expression")?;
        let callee = call.children.first()?;
        let [receiver, _, method] = callee.children.as_slice() else { return None };
        declared_name(method).filter(|method| PER_ELEMENT.contains(method))?;
        let array = self.type_of(receiver, above.get(..at)?, depth)?;
        Some(array.strip_prefix('[')?.strip_suffix(']')?.trim_end_matches(['?', '!']).to_owned())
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

    /// The type each place below `node` that gives `name` a meaning says: every identifier that is
    /// not a plain use, a member name, a type or an argument label.
    fn bindings(&self, node: &'a SyntaxNode, name: &str, above: &[&'a SyntaxNode], depth: usize, path: &mut Vec<&'a SyntaxNode>, found: &mut Vec<Option<String>>) {
        if node.kind == "Identifier" {
            if token(node) == Some(name) && is_binder(path) {
                found.push(self.says(path, above, depth));
            }
            return;
        }
        path.push(node);
        node.children.iter().for_each(|part| self.bindings(part, name, above, depth, path, found));
        path.pop();
    }

    /// The type that the declaration above an identifier writes or creates.
    fn says(&self, path: &[&'a SyntaxNode], above: &[&'a SyntaxNode], depth: usize) -> Option<String> {
        let annotated = |node: &SyntaxNode| child(node, "type_annotation").map(written);
        let holder = |kind: &str| path.iter().rev().take(DECLARATION_DEPTH).position(|node| node.kind == kind).map(|back| path.len() - 1 - back);
        if let Some(at) = holder("parameter").or_else(|| holder("closure_parameter")).or_else(|| holder("variable_declaration")) {
            return annotated(path[at]);
        }
        if holder("closure_parameter_clause_identifier_list").is_some() {
            let around: Vec<&SyntaxNode> = above.iter().chain(path).copied().collect();
            return self.element(&around, depth);
        }
        let initializer = path[holder("pattern_initializer")?];
        child(initializer, "pattern").and_then(annotated).or_else(|| {
            let value = child(child(initializer, "initializer")?, "expression")?;
            self.type_of(value, above, depth)
        })
    }
}

fn is_binder(path: &[&SyntaxNode]) -> bool {
    let [.., grand, parent] = path else { return false };
    let uses = ["primary_expression", "postfix_expression", "type_name", "function_name", "function_call_argument", "external_parameter_name"];
    matches!(parent.kind.as_str(), "declaration_identifier" | "label_identifier") && !uses.contains(&grand.kind.as_str())
}
