//! `swift-redundant-nil-coalescing`: `x ?? nil`. The operator flattens a double optional, so the
//! rule reports it only where the file shows that `x` is a single optional (`high`), reports it
//! `low` where it cannot tell, and stays silent where `x` is declared as a double optional or is
//! the value of a dictionary whose values are optional.
use super::trees::{child, descendants, leaves, token};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{Certainty, SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

/// The check of the rule.
pub struct RedundantNilCoalescing {
    /// The rule's message.
    pub message: String,
}

/// What the file says about the type of an expression.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Optionality {
    Single,
    Double,
    Unknown,
}

/// The declared types of the names of one file, and its generic parameters.
struct Declared<'a> {
    types: BTreeMap<String, Vec<&'a SyntaxNode>>,
    /// The names that some declaration gives no written type: they may be anything.
    untyped: BTreeSet<String>,
    generics: BTreeSet<String>,
}

impl RuleCheck for RedundantNilCoalescing {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let declared = Declared::of(root);
        let mut found = Vec::new();
        for expression in descendants(root, "expression") {
            let Some(operations) = child(expression, "binary_expressions") else { continue };
            for (index, operation) in operations.children.iter().enumerate() {
                if operation.kind == "binary_expression" && coalesces_with_nil(operation) {
                    let lhs = if index == 0 { child(expression, "prefix_expression") } else { None };
                    let certainty = match lhs.map_or(Optionality::Unknown, |lhs| declared.optionality(lhs)) {
                        Optionality::Double => continue,
                        Optionality::Single => Certainty::High,
                        Optionality::Unknown => Certainty::Low,
                    };
                    found.push(RuleMatch::at(operation.span, self.message.clone()).with_certainty(certainty));
                }
            }
        }
        found
    }
}

/// `?? nil`: the operator is `??` and the right operand is the literal `nil`.
fn coalesces_with_nil(operation: &SyntaxNode) -> bool {
    let operator = child(operation, "binary_operator").map(texts).unwrap_or_default();
    let operand = child(operation, "prefix_expression").map(texts).unwrap_or_default();
    operator == ["?", "?"] && operand == ["nil"]
}

fn texts(node: &SyntaxNode) -> Vec<&str> {
    leaves(node).into_iter().filter_map(token).collect()
}

impl<'a> Declared<'a> {
    fn of(root: &'a SyntaxNode) -> Self {
        let mut declared = Self { types: BTreeMap::new(), untyped: BTreeSet::new(), generics: BTreeSet::new() };
        for generic in descendants(root, "generic_parameter") {
            declared.generics.extend(texts(generic).first().map(|name| (*name).to_owned()));
        }
        for parameter in descendants(root, "parameter") {
            let name = child(parameter, "local_parameter_name").or_else(|| child(parameter, "external_parameter_name"));
            declared.add(name, child(parameter, "type_annotation"));
        }
        for pattern in descendants(root, "pattern") {
            declared.add(child(pattern, "identifier_pattern"), child(pattern, "type_annotation"));
        }
        for names in descendants(root, "closure_parameter_clause_identifier_list") {
            declared.untyped.extend(texts(names).into_iter().map(str::to_owned));
        }
        for variable in descendants(root, "variable_declaration") {
            declared.add(child(variable, "variable_name"), child(variable, "type_annotation"));
        }
        declared
    }

    fn add(&mut self, name: Option<&SyntaxNode>, annotation: Option<&'a SyntaxNode>) {
        let Some(name) = name.map(|name| texts(name).concat()) else { return };
        match annotation.and_then(|annotation| child(annotation, "type_")) {
            Some(type_) => self.types.entry(name).or_default().push(type_),
            None => {
                self.untyped.insert(name);
            }
        }
    }

    /// What `lhs` is when it is a declared name, `self.name`, or a subscript of one.
    fn optionality(&self, lhs: &SyntaxNode) -> Optionality {
        let Some(postfix) = single(lhs, "postfix_expression") else { return Optionality::Unknown };
        match subscript_receiver(postfix) {
            Some((receiver, true)) => self.of_subscript(receiver),
            Some((receiver, false)) => self.of_name(receiver),
            None => Optionality::Unknown,
        }
    }

    fn of_name(&self, name: &str) -> Optionality {
        self.agreed(name, |type_| self.optional_depth(type_))
    }

    fn of_subscript(&self, name: &str) -> Optionality {
        self.agreed(name, |type_| self.element(type_))
    }

    /// The answer all declarations of `name` give, or unknown when they differ or there is none.
    fn agreed(&self, name: &str, answer: impl Fn(&SyntaxNode) -> Optionality) -> Optionality {
        if self.untyped.contains(name) {
            return Optionality::Unknown;
        }
        let answers: BTreeSet<u8> = self.types.get(name).into_iter().flatten().map(|type_| answer(type_) as u8).collect();
        match answers.into_iter().collect::<Vec<_>>().as_slice() {
            [only] if *only == Optionality::Single as u8 => Optionality::Single,
            [only] if *only == Optionality::Double as u8 => Optionality::Double,
            _ => Optionality::Unknown,
        }
    }

    /// `T?` is a single optional, `T??` a double one; a `T` that may be a generic parameter, or a
    /// type that is not written with `?`, is not known.
    fn optional_depth(&self, type_: &SyntaxNode) -> Optionality {
        let (inner, marks) = unwrap_marks(type_);
        match marks {
            1 if self.may_be_optional(inner) => Optionality::Unknown,
            1 => Optionality::Single,
            n if n >= 2 => Optionality::Double,
            _ => Optionality::Unknown,
        }
    }

    /// What a subscript of a value of `type_` is: an element of `[V]` or a value of `[K: V]` is
    /// optional when `V` is; a dictionary lookup adds one level to that.
    fn element(&self, type_: &SyntaxNode) -> Optionality {
        let (inner, marks) = unwrap_marks(type_);
        let collection = if marks == 0 { inner } else { return Optionality::Unknown };
        match collection.children.iter().find(|c| matches!(c.kind.as_str(), "array_type" | "dictionary_type")) {
            Some(array) if array.kind == "array_type" => self.of_element(array, 0),
            Some(dictionary) => self.of_element(dictionary, 1),
            None => Optionality::Unknown,
        }
    }

    fn of_element(&self, collection: &SyntaxNode, lookup: usize) -> Optionality {
        let Some(value) = collection.children.iter().rfind(|c| c.kind == "type_") else { return Optionality::Unknown };
        let (inner, marks) = unwrap_marks(value);
        let depth = marks + lookup;
        match depth {
            _ if self.may_be_optional(inner) && marks == 0 => Optionality::Unknown,
            1 => Optionality::Single,
            n if n >= 2 => Optionality::Double,
            _ => Optionality::Unknown,
        }
    }

    /// Whether a type written without `?` may still be an optional: a generic parameter, `Optional<…>`
    /// or an implicitly unwrapped type.
    fn may_be_optional(&self, type_: &SyntaxNode) -> bool {
        let words = texts(type_);
        words.iter().any(|word| *word == "Optional" || *word == "!" || self.generics.contains(*word))
    }
}

/// The type below the `?` marks of an optional type, and the number of marks.
fn unwrap_marks(type_: &SyntaxNode) -> (&SyntaxNode, usize) {
    let mut current = type_;
    let mut marks = 0;
    while let [inner, mark] = current.children.as_slice()
        && inner.kind == "type_"
        && token(mark) == Some("?")
    {
        marks += 1;
        current = inner;
    }
    (current, marks)
}

/// The node below a chain of single-child wrappers that has kind `kind`.
fn single<'a>(node: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    let mut current = node;
    loop {
        if current.kind == kind {
            return Some(current);
        }
        match current.children.as_slice() {
            [only] => current = only,
            _ => return None,
        }
    }
}

/// The name a postfix expression reads, and whether it is subscripted: `name`, `self.name` and
/// `name[…]`, `self.name[…]`.
fn subscript_receiver(postfix: &SyntaxNode) -> Option<(&str, bool)> {
    let subscripted = matches!(postfix.children.as_slice(), [_, open, _, close] if token(open) == Some("[") && token(close) == Some("]"));
    let receiver = if subscripted { postfix.children.first()? } else { postfix };
    named(receiver).map(|name| (name, subscripted))
}

fn named(node: &SyntaxNode) -> Option<&str> {
    let words = texts(node);
    match words.as_slice() {
        [name] if node_is_name(node) => Some(name),
        ["self", ".", name] => Some(name),
        _ => None,
    }
}

/// Whether `node` is one plain name: no call, subscript or member chain.
fn node_is_name(node: &SyntaxNode) -> bool {
    leaves(node).len() == 1
}
