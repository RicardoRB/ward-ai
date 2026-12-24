//! Whether the receiver of a method call is known to be an array: the type facts say so, or the
//! file itself does (a literal, `Array.from`, a variable of one that is never written again, a
//! written array type). An unknown type is not an array.

use super::support::is_class;
use crate::domain::checks::type_text::{is_function_type, split_outer};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::ReferenceAccess;
use ward_analysis_api::domain::types::{TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::{ScopeView, first_leaf, leaf_text, leaves, visits};

const EXPRESSION: &str = "singleExpression";
/// How far a variable of a variable is followed.
const MAX_DEPTH: usize = 16;
/// The array types that are written by their name.
const ARRAY_TYPES: [&str; 17] = [
    "Array", "ReadonlyArray", "TemplateStringsArray", "RegExpMatchArray", "RegExpExecArray",
    "Int8Array", "Uint8Array", "Uint8ClampedArray", "Int16Array", "Uint16Array", "Int32Array",
    "Uint32Array", "Float16Array", "Float32Array", "Float64Array", "BigInt64Array", "BigUint64Array",
];
/// The calls of a global that give an array.
const ARRAY_CALLS: [&str; 6] =
    ["Array", "Array.from", "Array.of", "Object.keys", "Object.values", "Object.entries"];
/// The methods of an array that give an array.
const CHAINED: [&str; 13] = [
    "concat", "copyWithin", "fill", "filter", "flat", "flatMap", "map", "reverse", "slice", "sort",
    "toReversed", "toSorted", "toSpliced",
];
/// The nodes that declare a name that may carry a type or an initial value.
const DECLARATIONS: [&str; 8] = [
    "variableDeclaration",
    "requiredParameter",
    "optionalParameter",
    "restParameter",
    "formalParameterArg",
    "lastFormalParameterArg",
    "propertyMemberDeclaration",
    "fieldDefinition",
];
/// The modifiers that make a constructor parameter a field.
const PROPERTY_MODIFIERS: [&str; 3] = ["accessibilityModifier", "'readonly'", "'override'"];

/// What one unit says about its arrays.
pub(super) struct Arrays<'u> {
    types: &'u UnitTypeFacts,
    /// The declarations by the offset where their name starts.
    declarations: BTreeMap<usize, &'u SyntaxNode>,
    /// The declaration that each resolved name of the unit refers to, by the offset of the name.
    names: BTreeMap<usize, usize>,
    /// The declarations whose variable is written again, by the offset where their name starts.
    reassigned: BTreeSet<usize>,
}

impl<'u> Arrays<'u> {
    pub(super) fn new(root: &'u SyntaxNode, view: Option<&'u ScopeView>, types: &'u UnitTypeFacts) -> Self {
        let mut names = BTreeMap::new();
        let mut reassigned = BTreeSet::new();
        for reference in view.iter().flat_map(|view| view.scopes().references()) {
            let Some(binding) = &reference.resolved else { continue };
            let declared = binding.declaration.start_offset();
            names.insert(reference.span.start_offset(), declared);
            // the declaration writes its initial value at the name itself
            if reference.access != ReferenceAccess::Read && reference.span.start_offset() != declared {
                reassigned.insert(declared);
            }
        }
        Self { types, declarations: declarations(root), names, reassigned }
    }

    /// Whether `value`, below `ancestors`, is known to be an array.
    pub(super) fn holds(&self, value: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
        self.known(value, ancestors, 0)
    }

    fn known(&self, value: &SyntaxNode, ancestors: &[&SyntaxNode], depth: usize) -> bool {
        depth < MAX_DEPTH
            && (self.types.type_of(&value.span).is_some_and(is_array_type)
                || self.written(value, ancestors, depth + 1))
    }

    /// Whether the syntax of `value` shows an array.
    fn written(&self, value: &SyntaxNode, ancestors: &[&SyntaxNode], depth: usize) -> bool {
        match value.children.as_slice() {
            [] => value.kind == "Identifier" && self.named(value, ancestors, depth),
            [only] => only.kind == "arrayLiteral" || self.written(only, ancestors, depth),
            [open, inner, close] if open.kind == "'('" && close.kind == "')'" => {
                self.known(inner, ancestors, depth)
            }
            [object, dot, member] if matches!(dot.kind.as_str(), "'.'" | "'?.'") => {
                self.field(object, member, ancestors)
            }
            [inner, bang] if bang.kind == "'!'" => self.known(inner, ancestors, depth),
            [inner, keyword, ty] if keyword.kind == "'as'" => self.asserted(inner, ty, ancestors, depth),
            [test, mark, yes, colon, no] if mark.kind == "'?'" && colon.kind == "':'" => {
                (is_array_test(test, yes) || self.known(yes, ancestors, depth)) && self.known(no, ancestors, depth)
            }
            [new, name, ..] if new.kind == "'new'" => is_array_name(&joined(name)),
            [callee, .., arguments] if arguments.kind == "arguments" => self.called(callee, ancestors, depth),
            _ => false,
        }
    }

    /// `value as T[]`, or `value as const` of an array.
    fn asserted(&self, inner: &SyntaxNode, ty: &SyntaxNode, ancestors: &[&SyntaxNode], depth: usize) -> bool {
        let text = type_text(ty);
        if text == "const" { self.known(inner, ancestors, depth) } else { is_array_text(&text) }
    }

    /// A call of a global that gives an array, or of an array method on an array.
    fn called(&self, callee: &SyntaxNode, ancestors: &[&SyntaxNode], depth: usize) -> bool {
        let name = joined(callee);
        if ARRAY_CALLS.contains(&name.as_str()) || is_typed_factory(&name) {
            return true;
        }
        let [object, dot, member] = callee.children.as_slice() else { return false };
        if !matches!(dot.kind.as_str(), "'.'" | "'?.'") {
            return false;
        }
        let method = joined(member);
        (method == "split" && is_string(object))
            || (CHAINED.contains(&method.as_str()) && self.known(object, ancestors, depth))
    }

    /// A name whose declaration writes an array type, is a rest parameter, or is a variable of an
    /// array that is never written again.
    fn named(&self, name: &SyntaxNode, ancestors: &[&SyntaxNode], depth: usize) -> bool {
        self.names
            .get(&name.span.start_offset())
            .is_some_and(|declared| self.declares_array(*declared, ancestors, depth))
    }

    fn declares_array(&self, declared: usize, ancestors: &[&SyntaxNode], depth: usize) -> bool {
        let Some(node) = self.declarations.get(&declared) else { return false };
        if matches!(node.kind.as_str(), "restParameter" | "lastFormalParameterArg") {
            return true;
        }
        if child(node, "typeAnnotation").is_some() {
            return writes_array_type(node);
        }
        node.kind == "variableDeclaration"
            && !self.reassigned.contains(&declared)
            && initial_value(node).is_some_and(|value| self.known(value, ancestors, depth))
    }

    /// `this.name` where the class writes an array type for the field `name`.
    fn field(&self, object: &SyntaxNode, member: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
        if joined(object) != "this" {
            return false;
        }
        let name = joined(member);
        ancestors.iter().rev().find(|node| is_class(node)).is_some_and(|class| {
            fields(class).iter().any(|field| {
                declared_name(field).is_some_and(|leaf| leaf_text(leaf) == name) && writes_array_type(field)
            })
        })
    }
}

/// The fields of a class: its members and the parameter properties of its constructor, without
/// those of a class nested in it.
fn fields(class: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    let mut work: Vec<&SyntaxNode> = class.children.iter().collect();
    while let Some(node) = work.pop() {
        if is_class(node) {
            continue;
        }
        match node.kind.as_str() {
            "propertyMemberDeclaration" | "fieldDefinition" => found.push(node),
            "formalParameterArg" if is_property(node) => found.push(node),
            _ => {}
        }
        work.extend(&node.children);
    }
    found
}

fn is_property(parameter: &SyntaxNode) -> bool {
    parameter.children.iter().any(|part| PROPERTY_MODIFIERS.contains(&part.kind.as_str()))
}

fn writes_array_type(declaration: &SyntaxNode) -> bool {
    child(declaration, "typeAnnotation")
        .and_then(|annotation| annotation.children.last())
        .is_some_and(|ty| is_array_text(&type_text(ty)))
}

/// The declarations of one name each, by the offset where the name starts.
fn declarations(root: &SyntaxNode) -> BTreeMap<usize, &SyntaxNode> {
    visits(root, &|kind| DECLARATIONS.contains(&kind))
        .into_iter()
        .filter_map(|visit| Some((declared_name(visit.node)?.span.start_offset(), visit.node)))
        .collect()
}

/// The name a declaration binds, when it is no destructuring pattern.
fn declared_name(declaration: &SyntaxNode) -> Option<&SyntaxNode> {
    let leaves = leaves(declaration);
    let at = leaves.iter().position(|leaf| leaf.kind == "Identifier")?;
    let pattern = leaves[..at].iter().any(|leaf| matches!(leaf.kind.as_str(), "'['" | "'{'"));
    (!pattern).then(|| leaves[at])
}

fn child<'a>(node: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    node.children.iter().find(|child| child.kind == kind)
}

/// The expression after `=`, also of a class field, which wraps it in an `initializer`.
fn initial_value(declaration: &SyntaxNode) -> Option<&SyntaxNode> {
    let owner = child(declaration, "initializer").unwrap_or(declaration);
    let at = owner.children.iter().position(|part| part.kind == "'='")?;
    owner.children.get(at + 1).filter(|value| value.kind == EXPRESSION)
}

fn joined(node: &SyntaxNode) -> String {
    leaves(node).iter().map(|leaf| leaf_text(leaf)).collect()
}

/// The text of a written type, with a space only between two words.
fn type_text(ty: &SyntaxNode) -> String {
    let word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '$');
    leaves(ty).iter().fold(String::new(), |mut text, leaf| {
        let next = leaf_text(leaf);
        if text.ends_with(word) && next.starts_with(word) {
            text.push(' ');
        }
        text.push_str(next);
        text
    })
}

fn is_string(value: &SyntaxNode) -> bool {
    first_leaf(value).is_some_and(|leaf| matches!(leaf.kind.as_str(), "StringLiteral" | "BackTick"))
        && leaves(value).last().is_some_and(|leaf| matches!(leaf.kind.as_str(), "StringLiteral" | "BackTick"))
}

fn is_array_name(name: &str) -> bool {
    ARRAY_TYPES.contains(&name)
}

/// Whether `test` is `Array.isArray(value)`.
fn is_array_test(test: &SyntaxNode, value: &SyntaxNode) -> bool {
    joined(test) == format!("Array.isArray({})", joined(value))
}

/// `Uint8Array.from` or `Uint8Array.of`.
fn is_typed_factory(name: &str) -> bool {
    name.split_once('.')
        .is_some_and(|(owner, member)| is_array_name(owner) && matches!(member, "from" | "of"))
}

fn is_array_type(ty: &TypeRef) -> bool {
    ty.array_depth > 0 || is_array_text(&ty.name)
}

/// Whether every member of a type is an array or a tuple, apart from `undefined` and `null`.
fn is_array_text(ty: &str) -> bool {
    let mut members = split_outer(ty, '|')
        .into_iter()
        .filter(|member| !matches!(*member, "" | "null" | "undefined"))
        .peekable();
    members.peek().is_some() && members.all(is_array_member)
}

fn is_array_member(member: &str) -> bool {
    if is_function_type(member) || member.starts_with("keyof ") || member.starts_with("typeof ") {
        return false;
    }
    let member = member.strip_prefix("readonly ").unwrap_or(member).trim();
    if let Some(inner) = member.strip_prefix("Readonly<").and_then(|rest| rest.strip_suffix('>')) {
        return is_array_text(inner);
    }
    if let Some(inner) = member.strip_prefix('(').and_then(|rest| rest.strip_suffix(')')) {
        return is_array_text(inner);
    }
    member.ends_with("[]")
        || (member.starts_with('[') && member.ends_with(']'))
        || is_array_name(member.split('<').next().unwrap_or(member))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_type_is_an_array_when_every_member_but_nullish_ones_is() {
        for array in [
            "string[]", "readonly string[]", "Array<A | B>", "ReadonlyArray<string>", "[string, number]",
            "(string | number)[]", "string[] | undefined", "A[] | B[] | null", "Uint8Array<ArrayBuffer>",
            "(() => void)[]", "Readonly<string[]>",
        ] {
            assert!(is_array_text(array), "{array}");
        }
        for other in [
            "Box", "undefined", "string[] | Box", "() => string[]", "keyof string[]", "Box[\"a\"]",
            "Promise<string[]>", "Iterable<string>", "any", "unknown",
        ] {
            assert!(!is_array_text(other), "{other}");
        }
    }
}
