//! `swift-flag-parameter-only-selects-branch`: a visible function whose `Bool` parameter only picks
//! a branch and that a call gives a literal `true` or `false`. A call in the same file is matched by
//! name; a call in another file only when its receiver is known (see `flag_callers`).
use super::flag_facts::{Argument, Literal, Slot};
use super::trees::{child, children, compact, descendants, token};
use ward_analysis_api::domain::ir::SyntaxNode;

/// A parameter of a function.
#[derive(Clone)]
pub(super) struct Parameter<'a> {
    external: &'a str,
    pub(super) local: &'a SyntaxNode,
    is_bool: bool,
    has_default: bool,
}

/// A function the check looks at.
#[derive(Clone)]
pub(super) struct Function<'a> {
    pub(super) name: &'a str,
    parameters: Vec<Parameter<'a>>,
    pub(super) body: &'a SyntaxNode,
}

pub(super) fn declared_name(node: &SyntaxNode) -> Option<&str> {
    descendants(node, "Identifier").first().and_then(|leaf| token(leaf))
}

fn parameter_of(node: &SyntaxNode) -> Option<Parameter<'_>> {
    let local = descendants(child(node, "local_parameter_name")?, "Identifier").into_iter().next()?;
    let external = child(node, "external_parameter_name").and_then(declared_name).or_else(|| token(local))?;
    let is_bool = child(node, "type_annotation").is_some_and(|annotation| compact(annotation) == ":Bool");
    Some(Parameter { external, local, is_bool, has_default: child(node, "default_argument_clause").is_some() })
}

fn parameters_of(declaration: &SyntaxNode) -> Option<Vec<Parameter<'_>>> {
    let clause = child(child(declaration, "function_signature")?, "parameter_clause")?;
    let Some(list) = child(clause, "parameter_list") else { return Some(Vec::new()) };
    children(list, "parameter").map(parameter_of).collect()
}

/// The access words and `override` of the modifiers of a function.
pub(super) fn modifier_words(declaration: &SyntaxNode) -> Vec<&str> {
    child(child(declaration, "function_head").unwrap_or(declaration), "declaration_modifiers")
        .map(|modifiers| super::trees::leaves(modifiers).into_iter().filter_map(token).collect())
        .unwrap_or_default()
}

fn is_visible(declaration: &SyntaxNode) -> bool {
    let words = modifier_words(declaration);
    !words.iter().any(|word| matches!(*word, "private" | "fileprivate" | "override"))
}

fn function_of(declaration: &SyntaxNode) -> Option<Function<'_>> {
    let body = child(declaration, "function_body")?;
    let name = declared_name(child(declaration, "function_name")?)?;
    Some(Function { name, parameters: parameters_of(declaration)?, body })
}

fn hides_members(node: &SyntaxNode) -> bool {
    let kinds = ["class_declaration", "struct_declaration", "enum_declaration", "extension_declaration", "actor_declaration"];
    kinds.contains(&node.kind.as_str())
        && children(node, "access_level_modifier").any(|modifier| matches!(compact(modifier).as_str(), "private" | "fileprivate"))
}

/// The visible functions: those not inside a body, a closure or a private type.
fn visible_functions<'a>(node: &'a SyntaxNode, found: &mut Vec<Function<'a>>) {
    for part in &node.children {
        match part.kind.as_str() {
            "function_body" | "closure_expression" | "initializer_body" => {}
            "function_declaration" => {
                if is_visible(part) {
                    found.extend(function_of(part));
                }
            }
            _ if hides_members(part) => {}
            _ => visible_functions(part, found),
        }
    }
}

fn is_negation(prefix: &SyntaxNode) -> bool {
    prefix.children.len() == 2 && prefix.children[0].kind == "prefix_operator" && compact(&prefix.children[0]) == "!"
}

fn starts_conditional(node: Option<&SyntaxNode>) -> bool {
    node.is_some_and(|node| node.children.first().is_some_and(|first| first.kind == "conditional_operator"))
}

/// Whether the operand `prefix` is the whole condition of a `?:`: it starts the expression and the
/// operator after it is `?`, or it is assigned by `=` and the next operator is `?`.
fn is_ternary_condition(prefix: &SyntaxNode, holder: &SyntaxNode, above: Option<&SyntaxNode>) -> bool {
    match holder.kind.as_str() {
        "expression" => holder.children.len() == 2 && starts_conditional(child(holder, "binary_expressions").and_then(|list| list.children.first())),
        "binary_expression" => {
            let assigns = holder.children.first().is_some_and(|operator| operator.kind == "binary_operator" && compact(operator) == "=");
            let next = above.and_then(|list| {
                let at = list.children.iter().position(|part| std::ptr::eq(part, holder))?;
                list.children.get(at + 1)
            });
            assigns && starts_conditional(next) && holder.children.last().is_some_and(|last| std::ptr::eq(last, prefix))
        }
        _ => false,
    }
}

/// Whether the operand `prefix` is the whole condition of an `if` or `guard`.
fn is_branch_condition(holder: &SyntaxNode, outer: &SyntaxNode, list: &SyntaxNode) -> bool {
    holder.kind == "expression" && holder.children.len() == 1 && outer.kind == "condition" && list.kind == "condition_list"
}

/// How one name use is read: a test, another use that disqualifies, or not a use of the parameter.
#[derive(Clone, Copy, PartialEq)]
enum Use {
    Test,
    Other,
    Unrelated,
}

/// Classifies the identifier leaf at the end of `path` (the nodes above it, outermost first).
fn classify(path: &[&SyntaxNode]) -> Use {
    let [.., grand, parent] = path else { return Use::Other };
    if parent.kind == "label_identifier" && grand.kind == "function_call_argument" {
        return Use::Unrelated;
    }
    if parent.kind != "declaration_identifier" {
        return Use::Other;
    }
    match grand.kind.as_str() {
        "postfix_expression" => Use::Unrelated,
        "primary_expression" => classify_operand(path),
        _ => Use::Other,
    }
}

/// Classifies the name used as an operand: the path ends with the nodes of a whole condition,
/// `statement > condition_list > condition > expression > prefix > postfix > primary > name`.
fn classify_operand(path: &[&SyntaxNode]) -> Use {
    let [.., owner, list, outer, holder, prefix, postfix, _, _] = path else { return Use::Other };
    let bare = postfix.kind == "postfix_expression" && postfix.children.len() == 1;
    let plain = prefix.kind == "prefix_expression" && (prefix.children.len() == 1 || is_negation(prefix));
    let branches = is_branch_condition(holder, outer, list) && owner_branches(owner);
    if bare && plain && (branches || is_ternary_condition(prefix, holder, Some(outer))) { Use::Test } else { Use::Other }
}

fn owner_branches(statement: &SyntaxNode) -> bool {
    matches!(statement.kind.as_str(), "if_statement" | "guard_statement")
}

/// Counts the uses of `name` below `node`: (tests, others).
fn tally<'a>(node: &'a SyntaxNode, name: &str, path: &mut Vec<&'a SyntaxNode>, counts: &mut (usize, usize)) {
    if node.children.is_empty() {
        if node.kind == "Identifier" && token(node) == Some(name) {
            match classify(path) {
                Use::Test => counts.0 += 1,
                Use::Other => counts.1 += 1,
                Use::Unrelated => {}
            }
        }
        return;
    }
    path.push(node);
    node.children.iter().for_each(|part| tally(part, name, path, counts));
    path.pop();
}

fn only_selects_branch(function: &Function<'_>, local: &SyntaxNode) -> bool {
    let mut counts = (0, 0);
    tally(function.body, token(local).unwrap_or_default(), &mut Vec::new(), &mut counts);
    counts.0 > 0 && counts.1 == 0
}

/// The arguments of a call: their labels and how they read as a literal.
pub(super) fn arguments_of(clause: &SyntaxNode) -> Vec<Argument> {
    let Some(list) = child(clause, "function_call_argument_list") else { return Vec::new() };
    children(list, "function_call_argument")
        .filter_map(|argument| {
            let label = child(argument, "label_identifier").and_then(declared_name);
            child(argument, "expression").map(|value| Argument(label.map(str::to_owned), literal_of(value)))
        })
        .collect()
}

fn literal_of(value: &SyntaxNode) -> Literal {
    let words = compact(value);
    if words != "true" && words != "false" {
        Literal::Other
    } else if descendants(value, "boolean_literal").is_empty() {
        Literal::Text
    } else {
        Literal::Boolean
    }
}

/// The name a call goes by: `name(...)`, `receiver.name(...)`.
fn callee_name(call: &SyntaxNode) -> Option<&str> {
    let callee = call.children.first().filter(|node| node.kind == "postfix_expression")?;
    let target = match callee.children.as_slice() {
        [primary] if primary.kind == "primary_expression" => primary,
        [_, dot, member] if dot.kind == "'.'" => member,
        _ => return None,
    };
    declared_name(target)
}

impl Function<'_> {
    /// What a call has to match to pass a literal for the parameter at `at`.
    pub(super) fn slot(&self, at: usize) -> Slot {
        let leading_plain = self.parameters[..at].iter().all(|before| !before.has_default);
        Slot { at, external: self.parameters[at].external.to_owned(), leading_plain }
    }
}

/// Whether the call passes a literal `true` or `false` for the parameter of `slot`.
pub(super) fn passes_literal(arguments: &[Argument], slot: &Slot) -> bool {
    let is_literal = |value: Literal| value == Literal::Boolean;
    if slot.external != "_" {
        return arguments.iter().any(|Argument(label, value)| label.as_deref() == Some(slot.external.as_str()) && is_literal(*value));
    }
    slot.leading_plain && arguments.get(slot.at).is_some_and(|Argument(label, value)| label.is_none() && is_literal(*value))
}

fn is_called_with_literal(root: &SyntaxNode, function: &Function<'_>, at: usize) -> bool {
    descendants(root, "postfix_expression").into_iter().any(|call| {
        let clause = call.children.get(1).filter(|part| part.kind == "function_call_argument_clause");
        clause.is_some_and(|clause| callee_name(call) == Some(function.name) && passes_literal(&arguments_of(clause), &function.slot(at)))
    })
}

fn signature<'a>(function: &'a Function<'a>) -> Vec<&'a str> {
    function.parameters.iter().map(|parameter| parameter.external).collect()
}

/// A `Bool` parameter of a visible function that only decides an `if`, `guard` or `?:`: the
/// function, its position, and whether a call of the same file passes a literal for it.
pub(super) struct Flag<'a> {
    pub(super) function: Function<'a>,
    pub(super) at: usize,
    pub(super) called_here: bool,
}

impl<'a> Flag<'a> {
    pub(super) fn parameter(&self) -> &Parameter<'a> {
        &self.function.parameters[self.at]
    }
}

/// The flag parameters of the file, those without a caller in it included.
pub(super) fn flags(root: &SyntaxNode) -> Vec<Flag<'_>> {
    let mut functions = Vec::new();
    visible_functions(root, &mut functions);
    let declared: Vec<Function<'_>> = descendants(root, "function_declaration").into_iter().filter_map(function_of).collect();
    let mut found = Vec::new();
    for function in functions {
        let twins = declared.iter().filter(|other| other.name == function.name && signature(other) == signature(&function)).count();
        let tested: Vec<usize> = function.parameters.iter().enumerate().filter(|(_, parameter)| parameter.is_bool && only_selects_branch(&function, parameter.local)).map(|(at, _)| at).collect();
        for at in tested {
            let called_here = twins <= 1 && is_called_with_literal(root, &function, at);
            found.push(Flag { function: function.clone(), at, called_here });
        }
    }
    found
}
