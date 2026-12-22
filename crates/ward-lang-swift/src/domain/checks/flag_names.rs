//! The type of a plain name: what the declaration that gives it writes or creates.
use super::flag_callers::{Index, enclosing_type, type_name};
use super::flag_parameter::declared_name;
use super::flag_types::{agreed, written};
use super::trees::{child, token};
use ward_analysis_api::domain::ir::SyntaxNode;

const SCOPES: [&str; 2] = ["function_declaration", "initializer_declaration"];
/// The nodes between an identifier and the parameter or binding that declares it, at most.
const DECLARATION_DEPTH: usize = 4;
/// The sequence methods that hand each element of an array to their closure.
const PER_ELEMENT: [&str; 6] = ["forEach", "map", "flatMap", "compactMap", "filter", "contains"];

impl<'a> Index<'a> {
    /// The type of the plain name `name`: what the calling function declares, else the property of
    /// its type, else the global constant or variable.
    pub(super) fn named(&self, name: &str, above: &[&'a SyntaxNode], depth: usize) -> Option<String> {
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
            return agreed(&found);
        }
        if let Some(owner) = enclosing_type(above).and_then(type_name)
            && let Some(of_property) = self.property(&owner, name, depth)
        {
            return Some(of_property);
        }
        for global in &self.globals {
            self.bindings(global, name, &[], depth, &mut Vec::new(), &mut found);
        }
        agreed(&found)
    }

    /// The element type of the array whose per-element method takes the closure that holds `above`.
    pub(super) fn element(&self, above: &[&'a SyntaxNode], depth: usize) -> Option<String> {
        let at = above.iter().rposition(|node| node.kind == "closure_expression")?;
        let call = above[..at].iter().rev().find(|node| node.kind == "postfix_expression")?;
        let callee = call.children.first()?;
        let [receiver, _, method] = callee.children.as_slice() else { return None };
        declared_name(method).filter(|method| PER_ELEMENT.contains(method))?;
        let array = self.type_of(receiver, above.get(..at)?, depth)?;
        Some(array.strip_prefix('[')?.strip_suffix(']')?.trim_end_matches(['?', '!']).to_owned())
    }

    /// The type each place below `node` that gives `name` a meaning says: every identifier that is
    /// not a plain use, a member name, a type or an argument label.
    pub(super) fn bindings(&self, node: &'a SyntaxNode, name: &str, above: &[&'a SyntaxNode], depth: usize, path: &mut Vec<&'a SyntaxNode>, found: &mut Vec<Option<String>>) {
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
