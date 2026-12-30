//! The checks of expressions and class members that read only the syntax tree.

use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{COMMENT_KIND, RuleCheck, text};
use ward_analysis_engine::domain::rule::RuleMatch;

const EXPRESSION: &str = "singleExpression";
const BINARY_PARTS: usize = 3;

/// The children of `node` that are not comments.
fn code(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    node.children
        .iter()
        .filter(|child| child.kind != COMMENT_KIND)
        .collect()
}

/// Reports a `+` chain that mixes string literals with other operands, which a template literal
/// says more plainly.
#[derive(Debug, Clone)]
pub struct StringConcatCheck {
    message: String,
}

impl StringConcatCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn visit(&self, node: &SyntaxNode, found: &mut Vec<RuleMatch>) {
        if !is_concatenation(node) {
            for child in &node.children {
                self.visit(child, found);
            }
            return;
        }
        let mut operands = Vec::new();
        collect_operands(node, &mut operands);
        let strings = operands
            .iter()
            .filter(|o| is_string_literal(&text(o)))
            .count();
        if strings > 0 && strings < operands.len() {
            found.push(RuleMatch::at(node.span, self.message.clone()));
        }
        for operand in operands {
            self.visit(operand, found);
        }
    }
}

impl RuleCheck for StringConcatCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        self.visit(root, &mut found);
        found
    }
}

fn is_concatenation(node: &SyntaxNode) -> bool {
    let parts = code(node);
    node.kind == EXPRESSION
        && parts.len() == BINARY_PARTS
        && parts[1].kind == "'+'"
        && parts[0].kind == EXPRESSION
        && parts[2].kind == EXPRESSION
}

fn collect_operands<'t>(node: &'t SyntaxNode, out: &mut Vec<&'t SyntaxNode>) {
    if is_concatenation(node) {
        let parts = code(node);
        collect_operands(parts[0], out);
        collect_operands(parts[2], out);
    } else if let Some(inner) = parenthesized(node) {
        collect_operands(inner, out);
    } else {
        out.push(node);
    }
}

/// The one expression inside `( ... )`.
fn parenthesized(node: &SyntaxNode) -> Option<&SyntaxNode> {
    let parts = code(node);
    let wraps = node.kind == EXPRESSION
        && parts.len() == BINARY_PARTS
        && parts[0].kind == "'('"
        && parts[2].kind == "')'"
        && parts[1].kind == "expressionSequence";
    if !wraps {
        return None;
    }
    let inside = code(parts[1]);
    (inside.len() == 1 && inside[0].kind == EXPRESSION).then(|| inside[0])
}

/// Whether `source` is one quoted string, or one template literal without a backtick inside.
fn is_string_literal(source: &str) -> bool {
    let chars: Vec<char> = source.chars().collect();
    let (Some(&quote), Some(&last)) = (chars.first(), chars.last()) else {
        return false;
    };
    if chars.len() < 2 || quote != last || !matches!(quote, '\'' | '"' | '`') {
        return false;
    }
    let inner = &chars[1..chars.len() - 1];
    if quote == '`' {
        return !inner.contains(&'`');
    }
    let mut index = 0;
    while index < inner.len() {
        match inner[index] {
            '\\' if index + 1 < inner.len() => index += 2,
            '\\' => return false,
            c if c == quote => return false,
            _ => index += 1,
        }
    }
    true
}

/// Reports a class member that repeats the name of an earlier member after another name came
/// between them, so the overloads of one name are not together.
#[derive(Debug, Clone)]
pub struct OverloadGroupingCheck {
    message: String,
}

const MEMBER_MODIFIERS: [&str; 10] = [
    "public",
    "private",
    "protected",
    "static",
    "readonly",
    "abstract",
    "override",
    "async",
    "declare",
    "accessor",
];

fn is_name(token: &str) -> bool {
    let mut chars = token.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_' || c == '$')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
}

fn leaf_texts(node: &SyntaxNode, out: &mut Vec<String>) {
    if node.children.is_empty() {
        out.push(node.fields.get("text").cloned().unwrap_or_default());
        return;
    }
    for child in &node.children {
        leaf_texts(child, out);
    }
}

/// The name a member declares: its first name token that is no modifier, `#name` for a private
/// one, empty when it declares none.
fn member_name(member: &SyntaxNode) -> String {
    let mut tokens = Vec::new();
    leaf_texts(member, &mut tokens);
    for (index, token) in tokens.iter().enumerate() {
        let next = tokens.get(index + 1);
        if token == "#"
            && let Some(next) = next
        {
            return format!("#{next}");
        }
        let accessor = matches!(token.as_str(), "get" | "set") && next.is_some_and(|n| is_name(n));
        if !accessor && !MEMBER_MODIFIERS.contains(&token.as_str()) && is_name(token) {
            return token.clone();
        }
    }
    String::new()
}

impl OverloadGroupingCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn misplaced(&self, body: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        let mut declared = BTreeSet::new();
        let mut previous = String::new();
        for member in code(body).into_iter().filter(|m| m.kind == "classElement") {
            let name = member_name(member);
            if name.is_empty() {
                previous.clear();
                continue;
            }
            if declared.contains(&name) && name != previous {
                matches.push(RuleMatch::at(member.span, self.message.clone()));
            }
            declared.insert(name.clone());
            previous = name;
        }
    }
}

impl RuleCheck for OverloadGroupingCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        super::modules::in_class_tails(root, |body, matches| self.misplaced(body, matches))
    }
}

const CLASS_TAIL: &str = "classTail";
const MAX_BASES: usize = 20;

/// The `typeReference` that a class extends.
fn extends(class: &SyntaxNode) -> Option<&SyntaxNode> {
    let heritage = class.children.iter().find(|child| child.kind == "classHeritage")?;
    let clause = heritage.children.iter().find(|child| child.kind == "classExtendsClause")?;
    clause.children.iter().find(|child| child.kind == "typeReference")
}

/// The classes of one body, or of the file outside every body, by name.
type Declared<'t> = BTreeMap<String, Vec<&'t SyntaxNode>>;

/// The classes that are visible at a place of the file: those of the file and of each body around
/// it that declares one, the innermost last.
struct Classes<'t>(Vec<Declared<'t>>);

fn holds_statements(node: &SyntaxNode) -> bool {
    matches!(node.kind.as_str(), "functionBody" | "arrowFunctionBody" | "block" | "classTail" | "namespaceDeclaration")
}

/// Adds the classes declared under `node` and outside every body below it.
fn declare<'t>(node: &'t SyntaxNode, found: &mut Declared<'t>) {
    if node.kind == "classDeclaration"
        && let Some(name) = node.children.iter().find(|child| child.kind == "identifier")
    {
        found.entry(text(name)).or_default().push(node);
    }
    for child in node.children.iter().filter(|child| !holds_statements(child)) {
        declare(child, found);
    }
}

impl<'t> Classes<'t> {
    fn of(root: &'t SyntaxNode) -> Self {
        let mut file = Declared::new();
        declare(root, &mut file);
        Self(vec![file])
    }

    /// Makes the classes that the body `node` declares visible; tells whether it declares any.
    fn enter(&mut self, node: &'t SyntaxNode) -> bool {
        if !holds_statements(node) {
            return false;
        }
        let mut own = Declared::new();
        node.children.iter().for_each(|child| declare(child, &mut own));
        let any = !own.is_empty();
        if any {
            self.0.push(own);
        }
        any
    }

    fn leave(&mut self) {
        self.0.pop();
    }

    /// Whether the constructor that a class extending `base` inherits is known to be `protected`,
    /// so a subclass constructor without a modifier makes it public.
    fn is_protected(&self, base: Option<&SyntaxNode>, depth: usize) -> bool {
        let Some(class) = self.named(base) else {
            return false;
        };
        let constructors = constructors(class);
        if constructors.is_empty() {
            return depth < MAX_BASES && self.is_protected(extends(class), depth + 1);
        }
        constructors.iter().any(|constructor| {
            constructor.children.iter().any(|child| child.kind == "accessibilityModifier" && text(child) == "protected")
        })
    }

    /// The one class of the file that `base` names.
    fn named(&self, base: Option<&SyntaxNode>) -> Option<&'t SyntaxNode> {
        let name = text(base?.children.iter().find(|child| child.kind == "typeName")?);
        match self.0.iter().rev().find_map(|declared| declared.get(&name)).map(Vec::as_slice) {
            Some([class]) => Some(*class),
            _ => None,
        }
    }

    /// Whether the class that `base` names is one of the file whose constructor anyone may call.
    fn is_public(&self, base: Option<&SyntaxNode>, depth: usize) -> bool {
        let Some(class) = self.named(base) else {
            return false;
        };
        let constructors = constructors(class);
        if constructors.is_empty() {
            return extends(class).is_none_or(|next| depth < MAX_BASES && self.is_public(Some(next), depth + 1));
        }
        constructors.iter().all(|constructor| {
            constructor.children.iter().filter(|child| child.kind == "accessibilityModifier").all(|modifier| text(modifier) == "public")
        })
    }
}

/// The constructors that `class` declares.
fn constructors(class: &SyntaxNode) -> Vec<&SyntaxNode> {
    class
        .children
        .iter()
        .filter(|child| child.kind == CLASS_TAIL)
        .flat_map(|tail| &tail.children)
        .flat_map(|element| &element.children)
        .filter(|child| child.kind == "constructorDeclaration")
        .collect()
}

/// Reports a constructor whose body only calls `super` with its own parameters, or is empty.
#[derive(Debug, Clone)]
pub struct UselessConstructorCheck {
    message: String,
}

const SHAPE_MODIFIERS: [&str; 4] = ["public", "private", "protected", "readonly"];

fn first_identifier(node: &SyntaxNode) -> Option<&SyntaxNode> {
    if node.kind == "Identifier" {
        return Some(node);
    }
    node.children.iter().find_map(first_identifier)
}

impl UselessConstructorCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn collect<'t>(&self, node: &'t SyntaxNode, classes: &mut Classes<'t>, base: Option<&'t SyntaxNode>, found: &mut Vec<RuleMatch>) {
        if Self::is_constructor(node) && Self::useless(node, classes, base) {
            found.push(RuleMatch::at(node.span, self.message.clone()));
        }
        // a class gives its members its own base, or none
        let base = if node.children.iter().any(|child| child.kind == CLASS_TAIL) { extends(node) } else { base };
        let entered = classes.enter(node);
        for child in &node.children {
            self.collect(child, classes, base, found);
        }
        if entered {
            classes.leave();
        }
    }

    fn is_constructor(node: &SyntaxNode) -> bool {
        node.kind == "constructorDeclaration"
            || node.kind == "methodDefinition" && {
                let mut tokens = Vec::new();
                leaf_texts(node, &mut tokens);
                tokens.first().is_some_and(|first| first == "constructor")
            }
    }

    fn useless(constructor: &SyntaxNode, classes: &Classes, base: Option<&SyntaxNode>) -> bool {
        let parts = code(constructor);
        let has_body = parts
            .iter()
            .any(|part| part.kind == "'{'" || part.kind == "functionBody");
        let restricted = parts
            .iter()
            .any(|part| part.kind == "accessibilityModifier" && text(part) != "public");
        if !has_body || restricted {
            return false;
        }
        let Some(arguments) = Self::forwarded_parameters(&parts) else {
            return false;
        };
        let body = Self::body_text(&parts);
        // A written `public` over a `super` call opens a protected or private constructor of the base,
        // so it is useless only when the base is known to have a public one.
        let written_public = parts.iter().any(|part| part.kind == "accessibilityModifier");
        if written_public && !body.is_empty() && !classes.is_public(base, 0) || !body.is_empty() && classes.is_protected(base, 0) {
            return false;
        }
        if arguments.is_empty() {
            return body.is_empty() || body == "super()" || body == "super();";
        }
        let call = format!("super({})", arguments.join(","));
        body == call || body == format!("{call};")
    }

    fn body_text(parts: &[&SyntaxNode]) -> String {
        let source = parts
            .iter()
            .find(|part| part.kind == "functionBody")
            .map(|body| text(body))
            .unwrap_or_default();
        let Some(inner) = source.strip_prefix('{') else {
            return source;
        };
        inner.strip_suffix('}').unwrap_or(inner).to_owned()
    }

    fn forwarded_parameters(parts: &[&SyntaxNode]) -> Option<Vec<String>> {
        let mut arguments = Vec::new();
        for list in parts
            .iter()
            .filter(|part| part.kind == "formalParameterList")
        {
            for parameter in code(list).into_iter().filter(|p| !p.children.is_empty()) {
                arguments.push(Self::forwarded_parameter(parameter)?);
            }
        }
        Some(arguments)
    }

    fn forwarded_parameter(parameter: &SyntaxNode) -> Option<String> {
        let rest = parameter.kind == "lastFormalParameterArg";
        if parameter.kind != "formalParameterArg" && !rest {
            return None;
        }
        let mut tokens = Vec::new();
        leaf_texts(parameter, &mut tokens);
        let plain = tokens.first().is_some_and(|first| {
            !SHAPE_MODIFIERS.contains(&first.as_str()) && !first.starts_with('@')
        }) && !tokens.iter().any(|token| token == "=" || token == "@");
        if !plain {
            return None;
        }
        let name = text(first_identifier(parameter)?);
        Some(if rest { format!("...{name}") } else { name })
    }
}

impl RuleCheck for UselessConstructorCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        self.collect(root, &mut Classes::of(root), None, &mut found);
        found
    }
}

/// Reports a condition of an `else if` chain that an earlier condition of the chain already
/// covers, so its branch can never run.
#[derive(Debug, Clone)]
pub struct DupeElseIfCheck {
    message: String,
}

const TEST: &str = "expressionSequence";

fn condition_of(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    statement
        .children
        .iter()
        .find(|child| child.kind == TEST)?
        .children
        .iter()
        .find(|child| child.kind == EXPRESSION)
}

fn else_if(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    let children = &statement.children;
    let at = (0..children.len().saturating_sub(1)).find(|i| text(&children[*i]) == "else")?;
    let branch = &children[at + 1];
    if branch.kind != "statement" {
        return None;
    }
    branch
        .children
        .iter()
        .find(|child| child.kind == "ifStatement")
}

fn unwrap_condition(node: &SyntaxNode) -> &SyntaxNode {
    let children = &node.children;
    if children.len() == BINARY_PARTS && text(&children[0]) == "(" && text(&children[2]) == ")" {
        return unwrap_condition(&children[1]);
    }
    if node.kind == TEST && children.len() == 1 {
        return unwrap_condition(&children[0]);
    }
    node
}

/// The operands and operator of `a && b` or `a || b`.
fn logical(node: &SyntaxNode) -> Option<(&SyntaxNode, String, &SyntaxNode)> {
    let children = &node.children;
    if children.len() != BINARY_PARTS {
        return None;
    }
    let operator = text(&children[1]);
    matches!(operator.as_str(), "&&" | "||").then(|| (&children[0], operator, &children[2]))
}

fn covered(condition: &SyntaxNode, facts: &BTreeSet<String>) -> bool {
    let node = unwrap_condition(condition);
    if facts.contains(&text(node)) {
        return true;
    }
    let Some((left, operator, right)) = logical(node) else {
        return false;
    };
    let (left, right) = (covered(left, facts), covered(right, facts));
    if operator == "&&" {
        left || right
    } else {
        left && right
    }
}

fn add_facts(condition: &SyntaxNode, facts: &mut BTreeSet<String>) {
    let node = unwrap_condition(condition);
    facts.insert(text(node));
    if let Some((left, _, right)) = logical(node).filter(|(_, op, _)| op == "||") {
        add_facts(left, facts);
        add_facts(right, facts);
    }
}

impl DupeElseIfCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn collect<'t>(
        &self,
        node: &'t SyntaxNode,
        found: &mut Vec<RuleMatch>,
        chained: &mut Vec<&'t SyntaxNode>,
    ) {
        if node.kind == "ifStatement" && !chained.iter().any(|seen| std::ptr::eq(*seen, node)) {
            self.chain(node, found, chained);
        }
        for child in &node.children {
            self.collect(child, found, chained);
        }
    }

    fn chain<'t>(
        &self,
        first: &'t SyntaxNode,
        found: &mut Vec<RuleMatch>,
        chained: &mut Vec<&'t SyntaxNode>,
    ) {
        let mut facts = BTreeSet::new();
        let mut current = Some(first);
        let mut first_condition = true;
        while let Some(statement) = current {
            if let Some(test) = condition_of(statement) {
                if !first_condition && covered(test, &facts) {
                    found.push(RuleMatch::at(test.span, self.message.clone()));
                }
                add_facts(test, &mut facts);
            }
            current = else_if(statement);
            chained.extend(current);
            first_condition = false;
        }
    }
}

impl RuleCheck for DupeElseIfCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        self.collect(root, &mut found, &mut Vec::new());
        found
    }
}

#[cfg(test)]
mod tests {
    use super::is_string_literal;

    #[test]
    fn a_string_literal_is_one_quoted_string() {
        assert!(is_string_literal("'a\\'b'"));
        assert!(is_string_literal("\"x\""));
        assert!(is_string_literal("`a ${b}`"));
        assert!(!is_string_literal("'a' + 'b'"));
        assert!(!is_string_literal("x"));
        assert!(!is_string_literal("'"));
    }
}
