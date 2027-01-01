//! `swift-trailing-closure`: a call whose last argument is a closure written inside the
//! parentheses, where a trailing closure would bind to the same parameter.
//!
//! An unlabelled trailing closure binds by the forward scan of SE-0286: to the first parameter after
//! those the parenthesised arguments take that can accept a closure. When the callee leaves out a
//! defaulted parameter between the argument before the closure and the closure's own parameter, and
//! that parameter can take a closure, the trailing closure binds to it instead (#1239). The check
//! reads the functions and initializers the project declares: a call to one of them is reported
//! only when, in every declaration whose labels fit the call, each parameter it leaves out before
//! the closure's own has a type that cannot hold a closure (a standard value type, a collection, or
//! a type or a typealias of one the project declares). A call whose callee the project does not
//! declare is reported when the closure is unlabelled or the only argument, and left alone when a
//! labelled closure follows other arguments, since only the callee shows where a trailing closure
//! binds.
use super::over_facts::{FactsCheck, Place};
use super::trees::{child, children, descendants, leaves, token};
use super::types::declared_name;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::rule::ProjectMatch;

const CALL: &str = "postfix_expression";
const CLAUSE: &str = "function_call_argument_clause";
const CLOSURE: &str = "closure_expression";
const TYPE_DECLARATIONS: [&str; 6] = [
    "class_declaration",
    "struct_declaration",
    "union_style_enum",
    "raw_value_style_enum",
    "protocol_declaration",
    "extension_declaration",
];
/// Standard types that hold no closure, so a trailing closure skips a parameter of one of them.
const VALUE_TYPES: [&str; 30] = [
    "Bool", "Character", "CGFloat", "CGPoint", "CGRect", "CGSize", "Data", "Date", "Decimal",
    "DispatchQoS", "DispatchQueue", "DispatchTime", "Double", "Duration", "Error", "Float", "Int",
    "Int16", "Int32", "Int64", "Int8", "OperationQueue", "RunLoop", "String", "Substring",
    "TimeInterval", "UInt", "URL", "URLRequest", "UUID",
];
/// How many typealiases deep a parameter type is followed.
const ALIAS_DEPTH: usize = 4;

/// The project check of the rule.
pub struct TrailingClosure {
    /// The rule's message.
    pub message: String,
}

impl FactsCheck for TrailingClosure {
    type Facts = ClosureFacts;

    fn read(&self, root: &SyntaxNode) -> ClosureFacts {
        let mut facts = ClosureFacts::default();
        facts.collect(root, None);
        collect_calls(root, None, false, &mut facts.calls);
        facts
    }

    fn report(&self, files: BTreeMap<&str, ClosureFacts>) -> Vec<ProjectMatch> {
        let declarations = Declarations::of(files.values());
        let mut found = Vec::new();
        for (path, file) in &files {
            found.extend(file.calls.iter().filter(|call| declarations.allows(call)).map(|call| ProjectMatch {
                path: (*path).to_owned(),
                span: Some(call.at.0),
                message: self.message.clone(),
            }));
        }
        found
    }
}

/// What a type says about whether it can hold a closure.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
enum TypeForm {
    /// An array or a dictionary, which holds none.
    Collection,
    /// A type by its name, which the project or the standard types decide.
    Named(String),
    /// Anything that may hold a closure.
    Other,
}

/// One parameter of a declared function or initializer.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Parameter {
    /// The argument label, or none for `_`.
    label: Option<String>,
    /// Whether the parameter has a default value, so a call may leave it out.
    defaulted: bool,
    /// Whether the parameter is variadic.
    variadic: bool,
    /// The type of the parameter; none without a type or with an attribute, such as
    /// `@escaping`.
    annotation: Option<TypeForm>,
}

/// What a call names as its callee.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
enum Callee {
    /// A function or method, or a type by its name for its initializers.
    Name(String),
    /// `T.init(...)` with the type `T`, or `self.init` and `super.init` with none.
    Init(Option<String>),
}

/// A call whose last argument is a closure inside the parentheses.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Call {
    /// What a finding points at: the called member's name, so a call deep in a chain is found
    /// where it is written, or the whole call when it has no member name.
    at: Place,
    callee: Option<Callee>,
    /// The label of each argument, in order; none for an unlabelled one.
    labels: Vec<Option<String>>,
}

impl Call {
    /// Whether the closure is labelled and follows other arguments: the shape whose trailing form
    /// only the callee's parameters decide.
    fn needs_callee(&self) -> bool {
        self.labels.len() > 1 && self.labels.last().is_some_and(Option::is_some)
    }
}

/// What one file declares that decides about a call, and its calls with a closure.
#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClosureFacts {
    /// Each function by its name, in document order.
    functions: Vec<(String, Vec<Parameter>)>,
    /// Each initializer by its type, in document order.
    initializers: Vec<(String, Vec<Parameter>)>,
    types: Vec<String>,
    /// Each typealias, in document order: the last one of a name counts.
    aliases: Vec<(String, TypeForm)>,
    calls: Vec<Call>,
}

/// Reading the declarations of a file.
impl ClosureFacts {
    fn collect(&mut self, node: &SyntaxNode, owner: Option<&str>) {
        match node.kind.as_str() {
            "function_declaration" | "protocol_method_declaration" => self.add_function(node),
            "initializer_declaration" | "protocol_initializer_declaration" => self.add_initializer(node, owner),
            "typealias_declaration" => self.add_alias(node),
            _ => {}
        }
        let named = TYPE_DECLARATIONS.contains(&node.kind.as_str()).then(|| declared_name(node)).flatten();
        if let (Some(name), false) = (&named, node.kind == "extension_declaration") {
            self.types.push(name.clone());
        }
        let inner = named.as_deref().or(owner);
        node.children.iter().for_each(|c| self.collect(c, inner));
    }

    fn add_function(&mut self, declaration: &SyntaxNode) {
        let name = child(declaration, "function_name").and_then(|n| child(n, "declaration_identifier")).and_then(identifier);
        let clause = child(declaration, "function_signature").and_then(|s| child(s, "parameter_clause"));
        if let (Some(name), Some(clause)) = (name, clause) {
            self.functions.push((name, parameters(clause)));
        }
    }

    fn add_initializer(&mut self, declaration: &SyntaxNode, owner: Option<&str>) {
        if let Some(clause) = child(declaration, "parameter_clause") {
            let owner = owner.unwrap_or_default().to_owned();
            self.initializers.push((owner, parameters(clause)));
        }
    }

    fn add_alias(&mut self, declaration: &SyntaxNode) {
        let name = child(declaration, "typealias_name").and_then(identifier);
        let target = child(declaration, "typealias_assignment").and_then(|a| child(a, "type_"));
        if let (Some(name), Some(target)) = (name, target) {
            self.aliases.push((name, type_form(target)));
        }
    }
}

/// The parameter lists of the functions and initializers the project declares, with the types and
/// typealiases it declares.
#[derive(Default)]
struct Declarations<'a> {
    functions: HashMap<&'a str, Vec<&'a [Parameter]>>,
    initializers: HashMap<&'a str, Vec<&'a [Parameter]>>,
    types: HashSet<&'a str>,
    aliases: HashMap<&'a str, &'a TypeForm>,
}

/// Deciding whether a call may use a trailing closure.
impl<'a> Declarations<'a> {
    /// The declarations of the files, given in path order.
    fn of(files: impl Iterator<Item = &'a ClosureFacts>) -> Self {
        let mut declarations = Self::default();
        for file in files {
            for (name, params) in &file.functions {
                declarations.functions.entry(name).or_default().push(params);
            }
            for (owner, params) in &file.initializers {
                declarations.initializers.entry(owner).or_default().push(params);
            }
            declarations.types.extend(file.types.iter().map(String::as_str));
            declarations.aliases.extend(file.aliases.iter().map(|(name, form)| (name.as_str(), form)));
        }
        declarations
    }

    /// The parameter lists a callee may name.
    fn candidates(&self, callee: &Callee) -> Vec<&'a [Parameter]> {
        let named = |table: &HashMap<&str, Vec<&'a [Parameter]>>, name: &str| table.get(name).cloned().unwrap_or_default();
        match callee {
            Callee::Name(name) if starts_upper(name) => [named(&self.functions, name), named(&self.initializers, name)].concat(),
            Callee::Name(name) => named(&self.functions, name),
            Callee::Init(Some(owner)) => named(&self.initializers, owner),
            Callee::Init(None) => self.initializers.values().flatten().copied().collect(),
        }
    }

    /// Whether the call is reported: by every declaration whose labels fit it, or by its shape
    /// when the project declares none.
    fn allows(&self, call: &Call) -> bool {
        let verdicts: Vec<bool> = call.callee.as_ref().map_or_else(Vec::new, |callee| {
            self.candidates(callee)
                .into_iter()
                .filter_map(|params| bind(params, &call.labels).map(|bound| self.safe(params, &bound)))
                .collect()
        });
        if verdicts.is_empty() {
            return !call.needs_callee();
        }
        verdicts.into_iter().all(|verdict| verdict)
    }

    /// Whether a trailing closure binds where the last argument does: every parameter the call
    /// leaves out between the argument before the closure and the closure's own parameter holds no
    /// closure, and the closure's parameter is no variadic one.
    fn safe(&self, params: &[Parameter], bound: &[usize]) -> bool {
        let Some((&target, before)) = bound.split_last() else {
            return false;
        };
        let first_free = before.last().map_or(0, |&previous| previous + 1);
        !params[target].variadic
            && params[first_free.min(target)..target].iter().all(|p| p.annotation.as_ref().is_some_and(|form| self.is_value_type(form, 0)))
    }

    /// Whether `form` is a type that holds no closure, following typealiases `depth` deep.
    fn is_value_type(&self, form: &TypeForm, depth: usize) -> bool {
        if depth > ALIAS_DEPTH {
            return false;
        }
        match form {
            TypeForm::Collection => true,
            TypeForm::Named(name) => match self.aliases.get(name.as_str()) {
                Some(target) => self.is_value_type(target, depth + 1),
                None => self.types.contains(name.as_str()) || VALUE_TYPES.contains(&name.as_str()),
            },
            TypeForm::Other => false,
        }
    }
}

/// What the syntax of `type_` says about it.
fn type_form(type_: &SyntaxNode) -> TypeForm {
    if !descendants(type_, "function_type").is_empty() {
        return TypeForm::Other;
    }
    let bare = unoptional(type_);
    match bare.kind.as_str() {
        "array_type" | "dictionary_type" => TypeForm::Collection,
        "type_identifier" => type_name(bare).map_or(TypeForm::Other, TypeForm::Named),
        _ => TypeForm::Other,
    }
}

/// The type below the optional marks, `any` and `some`, parentheses and single-child wrappers of
/// `type_`.
fn unoptional(type_: &SyntaxNode) -> &SyntaxNode {
    let mut current = type_;
    loop {
        let parts = code(current);
        let inner = match (current.kind.as_str(), &parts[..]) {
            ("type_", [only]) => *only,
            ("type_", [inner, mark]) if matches!(mark.kind.as_str(), "'?'" | "'!'") => *inner,
            ("type_", [keyword, inner]) if is_existential(keyword) => *inner,
            ("tuple_type", [_, list, _]) => match code(list)[..] {
                [element] if element.kind == "tuple_type_element" && code(element).len() == 1 => code(element)[0],
                _ => return current,
            },
            _ => return current,
        };
        current = inner;
    }
}

/// Whether a type keyword is `any` or `some`, which do not change what the type can hold.
fn is_existential(keyword: &SyntaxNode) -> bool {
    keyword.kind == "contextual_keyword" && leaves(keyword).first().and_then(|leaf| token(leaf)).is_some_and(|text| text == "any" || text == "some")
}

/// The last name of a type identifier, `C` of `A.B.C`.
fn type_name(identifier_node: &SyntaxNode) -> Option<String> {
    match child(identifier_node, "type_identifier") {
        Some(nested) => type_name(nested),
        None => child(identifier_node, "type_name").and_then(identifier),
    }
}

/// Whether a name starts with an upper-case letter, as a type name does.
fn starts_upper(name: &str) -> bool {
    name.chars().next().is_some_and(char::is_uppercase)
}

/// The spelling of an identifier without the backticks of an escaped keyword.
fn identifier(node: &SyntaxNode) -> Option<String> {
    let text = leaves(node).first().and_then(|leaf| token(leaf))?;
    Some(text.trim_matches('`').to_owned())
}

fn parameters(clause: &SyntaxNode) -> Vec<Parameter> {
    let Some(list) = child(clause, "parameter_list") else {
        return Vec::new();
    };
    children(list, "parameter").map(parameter).collect()
}

fn parameter(node: &SyntaxNode) -> Parameter {
    let name = child(node, "external_parameter_name").or_else(|| child(node, "local_parameter_name"));
    let label = name.and_then(identifier).filter(|label| label != "_");
    let annotation = child(node, "type_annotation").filter(|annotation| child(annotation, "attributes").is_none());
    Parameter {
        label,
        defaulted: child(node, "default_argument_clause").is_some(),
        variadic: child(node, "range_operator").is_some(),
        annotation: annotation.and_then(|annotation| child(annotation, "type_")).map(type_form),
    }
}

/// The parameter each argument binds to, or none when the labels do not fit the parameters.
fn bind(params: &[Parameter], labels: &[Option<String>]) -> Option<Vec<usize>> {
    let mut bound = Vec::with_capacity(labels.len());
    let mut next = 0;
    for label in labels {
        let at = (next..params.len()).find(|&i| params[i].label == *label)?;
        if params[next..at].iter().any(|p| !p.defaulted && !p.variadic) {
            return None;
        }
        bound.push(at);
        next = if params[at].variadic && label.is_none() { at } else { at + 1 };
    }
    let rest = bound.last().map_or(0, |&last| last + 1);
    params[rest..].iter().all(|p| p.defaulted || p.variadic).then_some(bound)
}

/// The children of a node that are code, not comments.
fn code(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    node.children.iter().filter(|c| c.kind != "comment").collect()
}

/// The expression below the single-child expression wrappers of `node`.
fn unwrapped(node: &SyntaxNode) -> &SyntaxNode {
    let mut current = node;
    while matches!(current.kind.as_str(), "expression" | "prefix_expression" | "postfix_expression") {
        match code(current)[..] {
            [only] => current = only,
            _ => break,
        }
    }
    current
}

/// Whether `node` is, through single-child wrappers, a closure.
fn is_closure(node: &SyntaxNode) -> bool {
    let mut current = node;
    loop {
        if current.kind == CLOSURE {
            return true;
        }
        match code(current)[..] {
            [only] => current = only,
            _ => return false,
        }
    }
}

fn has_closure(node: &SyntaxNode) -> bool {
    node.kind == CLOSURE || node.children.iter().any(has_closure)
}

/// The calls below `node` whose last argument is a closure inside the parentheses, outside
/// conditions, where a trailing closure is not allowed, and not already followed by one.
fn collect_calls(node: &SyntaxNode, parent: Option<&SyntaxNode>, in_condition: bool, out: &mut Vec<Call>) {
    let in_condition = in_condition || node.kind == "condition_list";
    // The sequence and `where` of a `for`, and the subject of a `switch`, stand before a brace too.
    let head = matches!(node.kind.as_str(), "for_in_statement" | "switch_statement");
    if node.kind == CALL && !in_condition && !parent.is_some_and(has_trailing_closure) {
        out.extend(call(node));
    }
    for c in &node.children {
        let head = head && !matches!(c.kind.as_str(), "code_block" | "switch_cases");
        collect_calls(c, Some(node), in_condition || head, out);
    }
}

fn has_trailing_closure(node: &SyntaxNode) -> bool {
    node.kind == CALL && child(node, "trailing_closure").is_some()
}

fn call(node: &SyntaxNode) -> Option<Call> {
    let parts = code(node);
    let (clause, head) = parts.split_last()?;
    if clause.kind != CLAUSE || head.is_empty() {
        return None;
    }
    let inside: Vec<&str> = code(clause).iter().map(|c| c.kind.as_str()).collect();
    if inside != ["'('", "function_call_argument_list", "')'"] {
        return None;
    }
    let arguments: Vec<&SyntaxNode> = child(clause, "function_call_argument_list").map(|list| children(list, "function_call_argument").collect()).unwrap_or_default();
    let (last, before) = arguments.split_last()?;
    if !closure_argument(last) || before.iter().any(|a| has_closure(a)) {
        return None;
    }
    let labels = arguments.iter().map(|a| child(a, "label_identifier").and_then(identifier)).collect();
    Some(Call { at: Place(callee_name(head[0]).unwrap_or(node).span), callee: callee(head[0]), labels })
}

/// Whether an argument is a closure, labelled or not, and nothing else.
fn closure_argument(argument: &SyntaxNode) -> bool {
    match code(argument)[..] {
        [expression] => is_closure(expression),
        [label, colon, expression] => label.kind == "label_identifier" && colon.kind == "':'" && is_closure(expression),
        _ => false,
    }
}

/// What the callee expression of a call names: the last identifier of a name or member chain.
fn callee(head: &SyntaxNode) -> Option<Callee> {
    let node = unwrapped(head);
    let parts = code(node);
    match node.kind.as_str() {
        "primary_expression" => parts.first().filter(|p| p.kind == "declaration_identifier").and_then(|p| identifier(p)).map(Callee::Name),
        "postfix_expression" => member(&parts),
        _ => None,
    }
}

/// The token that names the called member of a `receiver.member` callee.
fn callee_name(head: &SyntaxNode) -> Option<&SyntaxNode> {
    let node = unwrapped(head);
    if node.kind != "postfix_expression" {
        return None;
    }
    code(node).into_iter().rev().find(|p| p.kind != "generic_argument_clause").filter(|p| matches!(p.kind.as_str(), "declaration_identifier" | "'init'"))
}

/// The member a `receiver.member` expression names.
fn member(parts: &[&SyntaxNode]) -> Option<Callee> {
    let last = parts.iter().rev().find(|p| p.kind != "generic_argument_clause")?;
    match last.kind.as_str() {
        "declaration_identifier" => identifier(last).map(Callee::Name),
        "'init'" => {
            let receiver = parts.first().map(|r| unwrapped(r)).filter(|r| r.kind == "primary_expression");
            let owner = receiver.and_then(|r| child(r, "declaration_identifier")).and_then(identifier).filter(|name| starts_upper(name));
            Some(Callee::Init(owner))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn param(label: Option<&str>, defaulted: bool) -> Parameter {
        Parameter { label: label.map(str::to_owned), defaulted, variadic: false, annotation: None }
    }

    fn labels(names: &[Option<&str>]) -> Vec<Option<String>> {
        names.iter().map(|n| n.map(str::to_owned)).collect()
    }

    #[test]
    fn a_closure_after_a_left_out_parameter_of_unknown_type_is_not_safe() {
        let params = [param(None, false), param(Some("modifier"), true), param(Some("to"), true)];
        let bound = bind(&params, &labels(&[None, Some("to")])).expect("fits");
        assert_eq!(bound, vec![0, 2]);
        assert!(!Declarations::default().safe(&params, &bound));
    }

    #[test]
    fn a_closure_on_the_next_parameter_is_safe() {
        let params = [param(None, false), param(Some("completion"), false), param(Some("extra"), true)];
        let bound = bind(&params, &labels(&[None, Some("completion")])).expect("fits");
        assert!(Declarations::default().safe(&params, &bound));
    }

    #[test]
    fn labels_that_skip_a_required_parameter_do_not_fit() {
        let params = [param(Some("a"), false), param(Some("b"), false)];
        assert!(bind(&params, &labels(&[Some("b")])).is_none());
        assert!(bind(&params, &labels(&[Some("a")])).is_none());
        assert!(bind(&params, &labels(&[Some("c")])).is_none());
    }

    #[test]
    fn a_variadic_parameter_takes_several_unlabelled_arguments() {
        let variadic = Parameter { label: None, defaulted: false, variadic: true, annotation: None };
        let params = [variadic, param(Some("then"), false)];
        let bound = bind(&params, &labels(&[None, None, Some("then")])).expect("fits");
        assert_eq!(bound, vec![0, 0, 1]);
        assert!(Declarations::default().safe(&params, &bound));
    }
}
