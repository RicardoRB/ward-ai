//! The checks of how statements and members are ordered or changed: a `for` loop over an array
//! index, a control variable changed in the loop body, a `case` that falls through, object keys and
//! declarators out of order, a boolean expression with many operators and class members out of
//! order.

use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::{COMMENT_KIND, RuleCheck, Visit, leaf_text, leaves, text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_analysis_engine::domain::rule::RuleMatch;

const SINGLE: &str = "singleExpression";

fn child<'t>(node: &'t SyntaxNode, kind: &str) -> Option<&'t SyntaxNode> {
    node.children.iter().find(|part| part.kind == kind)
}

fn is_classic_for(node: &SyntaxNode) -> bool {
    node.children.iter().any(|part| part.kind == "';'")
}

/// The name a declarator binds when it is a plain identifier, in either grammar.
fn declared_name(declarator: &SyntaxNode) -> Option<String> {
    if let Some(name) = child(declarator, "identifierOrKeyWord") {
        return Some(text(name));
    }
    let target = child(declarator, "assignable")?;
    matches!(target.children.as_slice(), [only] if only.kind == "identifier").then(|| text(target))
}

fn declaration_list(node: &SyntaxNode) -> Option<&SyntaxNode> {
    child(node, "forVariableDeclarationList").or_else(|| child(node, "variableDeclarationList"))
}

/// The declared names, the test and the update of a classic `for` loop.
struct ForHeader<'t> {
    names: Vec<String>,
    declarations: Vec<&'t SyntaxNode>,
    test: Option<&'t SyntaxNode>,
    update: Option<&'t SyntaxNode>,
}

fn for_header(node: &SyntaxNode) -> Option<ForHeader<'_>> {
    if !is_classic_for(node) {
        return None;
    }
    let list = declaration_list(node)?;
    if child(list, "varModifier").is_some_and(|modifier| text(modifier) == "const") {
        return None;
    }
    let declarations: Vec<&SyntaxNode> = list.children.iter().filter(|part| part.kind == "variableDeclaration").collect();
    let names = declarations.iter().filter_map(|declaration| declared_name(declaration)).collect();
    let (mut seen, mut test, mut update) = (0, None, None);
    for part in &node.children {
        match part.kind.as_str() {
            "';'" => seen += 1,
            "')'" => break,
            "expressionSequence" if seen == 1 => test = Some(part),
            "expressionSequence" if seen == 2 => update = Some(part),
            _ => {}
        }
    }
    Some(ForHeader { names, declarations, test, update })
}

/// The nodes that make the body of a loop: whatever follows the closing parenthesis of its header.
fn body_nodes(node: &SyntaxNode) -> &[SyntaxNode] {
    let close = node.children.iter().rposition(|part| part.kind == "')'");
    close.map_or(&[], |index| &node.children[index + 1..])
}

fn is_plain_name(node: &SyntaxNode, names: &[String]) -> bool {
    node.kind == SINGLE
        && node.children.len() == 1
        && matches!(node.children[0].kind.as_str(), "identifierName" | "identifier")
        && names.contains(&text(node))
}

fn is_assignment_operator(part: &SyntaxNode) -> bool {
    part.kind == "'='" || part.kind == "assignmentOperator"
}

fn changes(node: &SyntaxNode, names: &[String]) -> bool {
    let parts = &node.children;
    let step = |part: &SyntaxNode| part.kind == "'++'" || part.kind == "'--'";
    match parts.as_slice() {
        [target, operator, _] => is_plain_name(target, names) && is_assignment_operator(operator),
        [first, second] => {
            is_plain_name(first, names) && step(second) || step(first) && is_plain_name(second, names)
        }
        _ => false,
    }
}

/// The changes of `names` below `node`; a classic `for` loop that declares a name of its own
/// shadows it, so that loop (header and body) changes its own counter, not this one.
fn changes_below(node: &SyntaxNode, names: &[String], found: &mut Vec<Span>) {
    if node.kind == SINGLE && changes(node, names) {
        found.push(node.span);
    }
    let inner = (node.kind == "iterationStatement").then(|| for_header(node)).flatten();
    let remaining: Vec<String> = match &inner {
        Some(header) => names.iter().filter(|name| !header.names.contains(name)).cloned().collect(),
        None => names.to_vec(),
    };
    if remaining.is_empty() {
        return;
    }
    for part in &node.children {
        changes_below(part, &remaining, found);
    }
}

/// A change of the variable a classic `for` loop declares, made in the body of the loop.
#[must_use]
pub fn modified_control_variable(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Span> {
    visits(root, &|kind| kind == "iterationStatement")
        .into_iter()
        .filter_map(|visit| {
            let header = for_header(visit.node)?;
            let mut found = Vec::new();
            for body in body_nodes(visit.node) {
                changes_below(body, &header.names, &mut found);
            }
            Some(found)
        })
        .flatten()
        .collect()
}

fn is_array_path(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && !name.ends_with('.')
        && name.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '$' | '.'))
}

/// The array of a loop `for (let i = 0; i < array.length; i++)`, when the header has that shape.
fn indexed_array(header: &ForHeader<'_>) -> Option<(String, String)> {
    let [declaration] = header.declarations.as_slice() else {
        return None;
    };
    let [name] = header.names.as_slice() else {
        return None;
    };
    let start = declaration.children.iter().rfind(|part| part.kind == SINGLE)?;
    let test = text(header.test?);
    let update = text(header.update?);
    let array = test.strip_prefix(&format!("{name}<"))?.strip_suffix(".length")?.to_owned();
    let steps = [format!("{name}++"), format!("++{name}"), format!("{name}+=1")];
    (text(start) == "0" && steps.contains(&update) && is_array_path(&array)).then(|| (name.clone(), array))
}

fn is_element_read(visit: &Visit<'_>, array: &str, name: &str) -> bool {
    let parts = &visit.node.children;
    let access = matches!(parts.as_slice(), [target, open, index, close]
        if text(target) == array && open.kind == "'['" && text(index) == name && close.kind == "']'");
    access && !is_written(visit)
}

fn is_written(visit: &Visit<'_>) -> bool {
    let Some(parent) = visit.parent().filter(|parent| parent.kind == SINGLE) else {
        return false;
    };
    let parts = &parent.children;
    let first = parts.first().is_some_and(|part| std::ptr::eq(part, visit.node));
    let target_of = first && parts.get(1).is_some_and(|part| is_assignment_operator(part) || part.kind == "'++'" || part.kind == "'--'");
    let operand_of = parts.first().is_some_and(|part| matches!(part.kind.as_str(), "'++'" | "'--'" | "'delete'"));
    target_of || operand_of
}

fn only_indexes(body: &[SyntaxNode], array: &str, name: &str) -> bool {
    let uses = body
        .iter()
        .flat_map(leaves)
        .filter(|leaf| leaf.kind == "Identifier" && leaf_text(leaf) == name)
        .count();
    let reads = body
        .iter()
        .flat_map(|part| visits(part, &|kind| kind == SINGLE))
        .filter(|visit| is_element_read(visit, array, name))
        .count();
    uses > 0 && uses == reads
}

/// A `for` loop whose index is only used to read the elements of the array it counts through.
#[must_use]
pub fn prefer_for_of(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Span> {
    visits(root, &|kind| kind == "iterationStatement")
        .into_iter()
        .filter(|visit| {
            let Some(header) = for_header(visit.node) else {
                return false;
            };
            let Some((name, array)) = indexed_array(&header) else {
                return false;
            };
            only_indexes(body_nodes(visit.node), &array, &name)
        })
        .map(|visit| visit.node.span)
        .collect()
}

static FALLS_THROUGH: LazyLock<Option<JavaRegex>> = LazyLock::new(|| JavaRegex::new(r"(?i)falls?[\s-]?through").ok());

fn last_statement(list: &SyntaxNode) -> Option<&SyntaxNode> {
    list.children.iter().rfind(|part| part.kind == "statement")
}

fn terminates(node: &SyntaxNode) -> bool {
    match node.kind.as_str() {
        "breakStatement" | "returnStatement" | "throwStatement" | "continueStatement" => true,
        "statement" => node.children.iter().filter(|part| part.kind != COMMENT_KIND).all(terminates),
        "block" => child(node, "statementList").and_then(last_statement).is_some_and(terminates),
        "ifStatement" => {
            let branches: Vec<&SyntaxNode> = node.children.iter().filter(|part| part.kind == "statement").collect();
            branches.len() == 2 && branches.iter().all(|branch| terminates(branch))
        }
        _ => false,
    }
}

fn clauses(block: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for part in &block.children {
        match part.kind.as_str() {
            "caseClauses" => found.extend(part.children.iter().filter(|clause| clause.kind == "caseClause")),
            "defaultClause" => found.push(part),
            _ => {}
        }
    }
    found
}

fn has_falls_through_comment(switch: &SyntaxNode, from: usize, to: usize) -> bool {
    let Some(pattern) = FALLS_THROUGH.as_ref() else {
        return false;
    };
    visits(switch, &|kind| kind == COMMENT_KIND)
        .iter()
        .any(|visit| visit.node.span.start_offset() >= from && visit.node.span.end_offset() <= to && pattern.is_match(leaf_text(visit.node)))
}

fn falls_into_next(switch: &SyntaxNode, current: &SyntaxNode, next: &SyntaxNode) -> bool {
    let Some(list) = child(current, "statementList") else {
        return false;
    };
    let Some(last) = last_statement(list) else {
        return false;
    };
    !terminates(last)
        && !has_falls_through_comment(switch, last.span.end_offset(), next.span.start_offset())
        && !ends_its_block_with_the_comment(switch, list, last)
}

/// Whether the clause is one block and the comment is the last thing inside it.
fn ends_its_block_with_the_comment(switch: &SyntaxNode, list: &SyntaxNode, last: &SyntaxNode) -> bool {
    let alone = list.children.iter().filter(|part| part.kind == "statement").count() == 1;
    let Some(block) = child(last, "block").filter(|_| alone) else {
        return false;
    };
    let from = child(block, "statementList")
        .and_then(last_statement)
        .map_or(block.span.start_offset(), |inner| inner.span.end_offset());
    has_falls_through_comment(switch, from, block.span.end_offset())
}

/// A `case` clause with statements that reaches the next clause without a jump or a comment that
/// says it does so on purpose.
#[must_use]
pub fn fall_through(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Span> {
    visits(root, &|kind| kind == "switchStatement")
        .into_iter()
        .filter_map(|visit| {
            let found = clauses(child(visit.node, "caseBlock")?);
            Some(
                found
                    .windows(2)
                    .filter(|pair| falls_into_next(visit.node, pair[0], pair[1]))
                    .map(|pair| pair[1].span)
                    .collect::<Vec<_>>(),
            )
        })
        .flatten()
        .collect()
}

enum Key {
    Spread,
    Computed,
    Name(String),
}

fn find_kind<'t>(node: &'t SyntaxNode, kind: &str) -> Option<&'t SyntaxNode> {
    if node.kind == kind {
        return Some(node);
    }
    node.children.iter().find_map(|part| find_kind(part, kind))
}

fn unquoted(name: &str) -> String {
    let inner = name.strip_prefix(['"', '\'']).and_then(|rest| rest.strip_suffix(['"', '\'']));
    inner.unwrap_or(name).to_owned()
}

fn key_of(property: &SyntaxNode) -> Key {
    let Some(first) = property.children.first() else {
        return Key::Computed;
    };
    if first.kind == "'...'" {
        return Key::Spread;
    }
    if first.kind == "identifierOrKeyWord" || property.children.len() == 1 && first.kind == SINGLE {
        return Key::Name(text(first));
    }
    match find_kind(property, "propertyName") {
        Some(name) if name.children.first().is_some_and(|part| part.kind == "'['") => Key::Computed,
        Some(name) => Key::Name(unquoted(&text(name))),
        None => Key::Computed,
    }
}

fn out_of_order_keys(literal: &SyntaxNode) -> Vec<Span> {
    let mut previous: Option<String> = None;
    let mut found = Vec::new();
    for property in literal.children.iter().filter(|part| part.kind == "propertyAssignment") {
        match key_of(property) {
            Key::Spread => previous = None,
            Key::Computed => {}
            Key::Name(name) => {
                if previous.as_ref().is_some_and(|last| name < *last) {
                    found.push(property.span);
                }
                previous = Some(name);
            }
        }
    }
    found
}

const PATTERN_PARENTS: [&str; 3] = ["variableDeclaration", "assignable", "bindingPattern"];

/// Whether the visit is a destructuring pattern, or inside one: a literal the grammar puts where
/// a declaration or an assignment names its targets, whose key order carries no meaning.
fn in_pattern(visit: &Visit<'_>) -> bool {
    let chain = visit.chain();
    chain.windows(2).any(|pair| {
        matches!(pair[1].kind.as_str(), "objectLiteral" | "arrayLiteral") && PATTERN_PARENTS.contains(&pair[0].kind.as_str())
    })
}

/// A property of an object literal whose key sorts before the key of the property above it.
#[must_use]
pub fn sort_keys(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Span> {
    visits(root, &|kind| kind == "objectLiteral")
        .into_iter()
        .filter(|visit| !in_pattern(visit))
        .flat_map(|visit| out_of_order_keys(visit.node))
        .collect()
}

/// Whether `declarator` reads one of `earlier` in its initializer, which fixes its place in the list.
fn reads_earlier(declarator: &SyntaxNode, earlier: &[(String, &SyntaxNode)]) -> bool {
    leaves(declarator).into_iter().skip(1).any(|leaf| earlier.iter().any(|(name, _)| *name == text(leaf)))
}

/// The first declarator of a `var`, `let` or `const` list whose name sorts before the one above it,
/// unless its initializer reads an earlier declarator of the list.
#[must_use]
pub fn sort_vars(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Span> {
    visits(root, &|kind| matches!(kind, "variableDeclarationList" | "forVariableDeclarationList"))
        .into_iter()
        .filter_map(|visit| {
            let named: Vec<(String, &SyntaxNode)> = visit
                .node
                .children
                .iter()
                .filter(|part| part.kind == "variableDeclaration")
                .filter_map(|part| Some((declared_name(part)?, part)))
                .collect();
            (1..named.len())
                .find(|&at| named[at].0 < named[at - 1].0 && !reads_earlier(named[at].1, &named[..at]))
                .map(|at| named[at].1.span)
        })
        .collect()
}

fn count_operators(node: &SyntaxNode) -> usize {
    if node.kind != SINGLE {
        return 0;
    }
    match node.children.as_slice() {
        [left, operator, right] if matches!(operator.kind.as_str(), "'&&'" | "'||'") => {
            1 + count_operators(left) + count_operators(right)
        }
        [open, inner, close] if open.kind == "'('" && inner.kind == "expressionSequence" && close.kind == "')'" => {
            inner.children.iter().map(count_operators).sum()
        }
        [operator, operand] if operator.kind == "'!'" => count_operators(operand),
        _ => 0,
    }
}

fn is_operand_part(node: &SyntaxNode) -> bool {
    node.kind == SINGLE
        && match node.children.as_slice() {
            [open, operator, close] => {
                matches!(operator.kind.as_str(), "'&&'" | "'||'") || open.kind == "'('" && close.kind == "')'"
            }
            [operator, _] => operator.kind == "'!'",
            _ => false,
        }
}

/// Reports a boolean expression with more `&&` and `||` operators than `max`.
#[derive(Debug, Clone)]
pub struct BooleanComplexityCheck {
    max: usize,
    message: String,
}

impl BooleanComplexityCheck {
    /// The check; `{value}` and `{max}` of the message are the count and the limit.
    #[must_use]
    pub const fn new(max: usize, message: String) -> Self {
        Self { max, message }
    }

    fn walk(&self, node: &SyntaxNode, included: bool, found: &mut Vec<RuleMatch>) {
        let inherited = match node.kind.as_str() {
            SINGLE => {
                let count = count_operators(node);
                if !included && count > self.max {
                    let message = self.message.replace("{value}", &count.to_string()).replace("{max}", &self.max.to_string());
                    found.push(RuleMatch::at(node.span, message));
                }
                is_operand_part(node)
            }
            "expressionSequence" => included,
            _ => false,
        };
        for part in &node.children {
            self.walk(part, inherited, found);
        }
    }
}

impl RuleCheck for BooleanComplexityCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        self.walk(root, false, &mut found);
        found
    }
}

const STATIC_FIELD: u8 = 0;
const INSTANCE_FIELD: u8 = 1;
const CONSTRUCTOR: u8 = 2;
const METHOD: u8 = 3;

fn is_function_valued(member: &SyntaxNode) -> bool {
    child(member, "initializer")
        .and_then(|initializer| child(initializer, SINGLE))
        .and_then(|value| value.children.first())
        .is_some_and(|first| first.kind == "anonymousFunction")
}

fn has_static_marker(parts: &[SyntaxNode]) -> bool {
    parts.iter().any(|part| text(part) == "static")
}

/// The group of a TypeScript member; its modifiers sit in the `propertyMemberBase`.
fn typescript_rank(member: &SyntaxNode) -> u8 {
    let base = child(member, "propertyMemberBase");
    let accessor = child(member, "getAccessor").is_some() || child(member, "setAccessor").is_some();
    if accessor || child(member, "callSignature").is_some() || is_function_valued(member) {
        return METHOD;
    }
    if base.is_some_and(|base| has_static_marker(&base.children)) { STATIC_FIELD } else { INSTANCE_FIELD }
}

/// The group of a JavaScript member; `static` is an identifier next to the definition.
fn javascript_rank(element: &SyntaxNode, member: &SyntaxNode) -> u8 {
    if member.kind == "methodDefinition" {
        let constructor = child(member, "classElementName").is_some_and(|name| text(name) == "constructor");
        return if constructor { CONSTRUCTOR } else { METHOD };
    }
    if is_function_valued(member) {
        return METHOD;
    }
    if has_static_marker(&element.children) { STATIC_FIELD } else { INSTANCE_FIELD }
}

fn rank(element: &SyntaxNode) -> Option<u8> {
    let member = element.children.iter().find(|part| {
        matches!(part.kind.as_str(), "propertyMemberDeclaration" | "constructorDeclaration" | "fieldDefinition" | "methodDefinition")
    })?;
    Some(match member.kind.as_str() {
        "constructorDeclaration" => CONSTRUCTOR,
        "propertyMemberDeclaration" => typescript_rank(member),
        _ => javascript_rank(element, member),
    })
}

/// A class member that comes after a member of a later group: static fields, instance fields,
/// constructors, then methods.
#[must_use]
pub fn declaration_order(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Span> {
    let mut found = Vec::new();
    for visit in visits(root, &|kind| kind == "classTail") {
        let mut highest = 0;
        for element in visit.node.children.iter().filter(|part| part.kind == "classElement") {
            let Some(group) = rank(element) else { continue };
            if group < highest {
                found.push(element.span);
            }
            highest = highest.max(group);
        }
    }
    found
}

fn is_assignment(node: &SyntaxNode) -> bool {
    node.kind == SINGLE
        && matches!(node.children.as_slice(), [target, operator, _] if target.kind == SINGLE && is_assignment_operator(operator))
}

/// Whether an assignment stands where the loop idioms and statements of one assignment put it: a
/// statement of its own, a loop header, an arrow function body or a link of a chain.
fn stands_alone(visit: &Visit<'_>) -> bool {
    let mut nested = false;
    for (depth, ancestor) in visit.ancestors.iter().rev().enumerate() {
        match ancestor.kind.as_str() {
            SINGLE if depth == 0 && is_assignment(ancestor) => return true,
            SINGLE => nested = true,
            "expressionSequence" => {}
            "iterationStatement" | "arrowFunctionBody" => return true,
            "expressionStatement" => return !nested,
            _ => return false,
        }
    }
    false
}

/// An assignment inside another expression, such as an argument, an initializer or a condition.
#[must_use]
pub fn inner_assignment(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Span> {
    visits(root, &|kind| kind == SINGLE)
        .into_iter()
        .filter(|visit| is_assignment(visit.node) && !stands_alone(visit))
        .map(|visit| visit.node.span)
        .collect()
}
