//! Metric rules: a body of `key=value` pairs that measures nodes of a kind (`lines`, `parameters`,
//! `decision-points`, `identifier-case`) and reports those past a limit or off a naming style.
use super::rule_check::RuleCheck;
use crate::domain::regex::JavaRegex;
use crate::domain::rule::{RuleConfigurationError, RuleMatch};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};

const TEXT: &str = "text";
const ASSIGN: &str = "=";
const ASSIGNMENT_PARTS: usize = 3;
const BACKTICK: char = '`';
// A type alias, or a call that builds a type: a type variable or a class made by a factory.
const TYPE_ALIAS: &str = "^[A-Za-z_][\\w.]*\\[.*\\]$|^[A-Za-z_][\\w.]*(?:\\[.*\\])?(?:\\|[A-Za-z_][\\w.]*(?:\\[.*\\])?)+$|^(?:\\w+\\.)*(?:TypeVar|NewType|TypeAlias|ParamSpec|TypeVarTuple|namedtuple|NamedTuple|TypedDict|make_dataclass|new_class|type)\\(";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Measurement {
    Lines,
    Parameters,
    DecisionPoints,
    IdentifierCase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NameStyle {
    Snake,
    Cap,
    Camel,
    SnakeOrUpper,
}

impl NameStyle {
    fn by_key(key: &str) -> Option<Self> {
        match key {
            "snake" => Some(Self::Snake),
            "cap" => Some(Self::Cap),
            "camel" => Some(Self::Camel),
            "snake-or-upper" => Some(Self::SnakeOrUpper),
            _ => None,
        }
    }

    const fn description(self) -> &'static str {
        match self {
            Self::Snake => "snake_case",
            Self::Cap => "CapWords",
            Self::Camel => "lowerCamelCase",
            Self::SnakeOrUpper => "snake_case or UPPER_SNAKE_CASE",
        }
    }

    fn matches(self, name: &str) -> bool {
        match self {
            Self::Snake => starts_and_all(name, |c| c.is_ascii_lowercase(), is_snake_char),
            Self::Cap => starts_and_all(name, |c| c.is_ascii_uppercase(), |c| c.is_ascii_alphanumeric()),
            Self::Camel => starts_and_all(name, |c| c.is_ascii_lowercase(), |c| c.is_ascii_alphanumeric()),
            Self::SnakeOrUpper => {
                Self::Snake.matches(name)
                    || starts_and_all(name, |c| c.is_ascii_uppercase(), is_upper_char)
            }
        }
    }
}

fn is_snake_char(c: char) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'
}

fn is_upper_char(c: char) -> bool {
    c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'
}

fn starts_and_all(name: &str, first: fn(char) -> bool, rest: fn(char) -> bool) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(first) && chars.all(rest)
}

#[derive(Debug, Clone)]
struct Target {
    kind: String,
    style: Option<NameStyle>,
}

#[derive(Debug, Clone)]
struct Keys {
    name: String,
    parameter_paths: Vec<Vec<String>>,
    receivers: BTreeSet<String>,
    skip_after: BTreeSet<String>,
    nested: BTreeSet<String>,
    decisions: BTreeSet<String>,
    exempt: Vec<Vec<String>>,
    exempt_names: BTreeSet<String>,
    exempt_modifiers: BTreeSet<String>,
    exempt_inherited_modifiers: BTreeSet<String>,
    exempt_type_aliases: bool,
    exempt_callbacks: bool,
    labels: BTreeMap<String, String>,
}

/// What a measurement found at a node.
struct Violation {
    span: Span,
    kind: String,
    name: String,
    value: usize,
    expected: String,
}

/// A parsed metric rule that reports through [`RuleCheck`].
#[derive(Debug, Clone)]
pub struct MetricCheck {
    measurement: Measurement,
    targets: Vec<Target>,
    max: usize,
    message: String,
    keys: Keys,
    type_alias: JavaRegex,
}

// Choosing what to check.
/// Whether the nearest class around a node names something it inherits from.
fn inherits(ancestors: &[&SyntaxNode]) -> bool {
    ancestors
        .iter()
        .rev()
        .find(|ancestor| ancestor.kind == "class_declaration")
        .is_some_and(|class| child_of(class, "type_inheritance_clause").is_some())
}

impl MetricCheck {
    /// Parses `body`, `measure=lines; node=funcdef; max=60; message=...`.
    ///
    /// # Errors
    /// Fails when a part has no `=`, a required key is missing, or a measurement or style is unknown.
    pub fn parse(body: &str) -> Result<Self, RuleConfigurationError> {
        let pairs = pairs_of(body)?;
        let required = |key: &str| {
            pairs
                .get(key)
                .cloned()
                .ok_or_else(|| invalid(&format!("metric rule is missing '{key}'")))
        };
        let measurement = match required("measure")?.as_str() {
            "lines" => Measurement::Lines,
            "parameters" => Measurement::Parameters,
            "decision-points" => Measurement::DecisionPoints,
            "identifier-case" => Measurement::IdentifierCase,
            _ => return Err(invalid("metric rule names an unknown measurement")),
        };
        let max = match pairs.get("max") {
            Some(value) => value.parse().map_err(|_| invalid("metric rule has a bad 'max'"))?,
            None => 0,
        };
        Ok(Self {
            measurement,
            targets: targets_of(&required("node")?)?,
            max,
            message: required("message")?,
            keys: keys_of(&pairs),
            type_alias: JavaRegex::new(TYPE_ALIAS).map_err(|_| invalid("bad type alias pattern"))?,
        })
    }

    fn collect<'t>(
        &self,
        node: &'t SyntaxNode,
        method: bool,
        ancestors: &mut Vec<&'t SyntaxNode>,
        callbacks: &BTreeSet<String>,
        found: &mut Vec<RuleMatch>,
    ) {
        for target in &self.targets {
            if node.kind == target.kind
                && !self.exempt(ancestors)
                && !self.fixed_signature(node, ancestors)
                && !self.is_callback(node, callbacks)
            {
                found.extend(self.check(node, target, method).map(|v| self.report(&v)));
            }
        }
        let in_class = in_class_body(node, method);
        ancestors.push(node);
        for child in &node.children {
            self.collect(child, in_class, ancestors, callbacks, found);
        }
        ancestors.pop();
    }

    /// A function a call of the file takes as an argument has the signature its caller fixes.
    fn is_callback(&self, node: &SyntaxNode, callbacks: &BTreeSet<String>) -> bool {
        self.keys.exempt_callbacks && callbacks.contains(&name_of(node, &self.keys.name))
    }

    fn exempt(&self, ancestors: &[&SyntaxNode]) -> bool {
        self.keys.exempt.iter().any(|path| {
            path.iter()
                .enumerate()
                .all(|(depth, kind)| nearest(ancestors, depth).is_some_and(|node| &node.kind == kind))
        })
    }

    /// A declaration whose signature another one fixes: it has a modifier of `exempt-modifiers`, or
    /// one of `exempt-inherited-modifiers` in a class that inherits.
    fn fixed_signature(&self, node: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
        has_modifier(node, &self.keys.exempt_modifiers)
            || (has_modifier(node, &self.keys.exempt_inherited_modifiers) && inherits(ancestors))
    }

    fn check(&self, node: &SyntaxNode, target: &Target, method: bool) -> Option<Violation> {
        match self.measurement {
            Measurement::Lines => self.lines(node),
            Measurement::Parameters => self.parameters(node, method),
            Measurement::DecisionPoints => self.decision_points(node),
            Measurement::IdentifierCase => self.identifier_case(node, target),
        }
    }
}

// Measuring a function.
impl MetricCheck {
    fn violation(&self, node: &SyntaxNode, value: usize) -> Violation {
        Violation {
            span: node.span,
            kind: self.label_of(node),
            name: name_of(node, &self.keys.name),
            value,
            expected: String::new(),
        }
    }

    /// What the message calls the node: the label the `labels` key gives its kind, else the kind.
    fn label_of(&self, node: &SyntaxNode) -> String {
        let kind = node.kind.as_str();
        self.keys.labels.get(kind).map_or_else(|| kind.to_owned(), Clone::clone)
    }

    fn lines(&self, node: &SyntaxNode) -> Option<Violation> {
        let lines = node.span.end_line() - node.span.start_line() + 1;
        (lines > self.max).then(|| self.violation(node, lines))
    }

    fn parameters(&self, node: &SyntaxNode, method: bool) -> Option<Violation> {
        let items: Vec<&SyntaxNode> = self
            .keys
            .parameter_paths
            .iter()
            .flat_map(|path| items_of(node, path, &self.keys.skip_after))
            .collect();
        let first_is_receiver = items
            .first()
            .is_some_and(|item| self.keys.receivers.contains(&name_of(item, &self.keys.name)));
        let receiver = usize::from(method && first_is_receiver);
        let count = items.len().saturating_sub(receiver);
        (count > self.max).then(|| self.violation(node, count))
    }

    fn decision_points(&self, node: &SyntaxNode) -> Option<Violation> {
        let complexity = 1 + self.decisions(node);
        (complexity > self.max).then(|| self.violation(node, complexity))
    }

    fn decisions(&self, node: &SyntaxNode) -> usize {
        node.children
            .iter()
            .filter(|child| !self.keys.nested.contains(child.kind.as_str()))
            .map(|child| self.counts(node, child) + self.decisions(child))
            .sum()
    }

    fn counts(&self, parent: &SyntaxNode, child: &SyntaxNode) -> usize {
        let decisions = &self.keys.decisions;
        let by_text = format!("{}#{}", child.kind, text_of(child));
        if decisions.contains(child.kind.as_str()) || decisions.contains(&by_text) {
            return 1;
        }
        let by_token = format!("{}>{}", parent.kind, child.kind.replace('\'', ""));
        usize::from(is_token(child) && decisions.contains(&by_token))
    }
}

// Naming and reporting.
impl MetricCheck {
    fn identifier_case(&self, node: &SyntaxNode, target: &Target) -> Option<Violation> {
        let declared = self.declared(node)?;
        if skipped(&declared) || self.keys.exempt_names.contains(&declared) {
            return None;
        }
        if self.keys.exempt_type_aliases && self.is_type_alias(node) {
            return None;
        }
        let style = target.style?;
        let bare = declared.replace(BACKTICK, "");
        if style.matches(bare.trim_start_matches('_')) {
            return None;
        }
        Some(Violation {
            span: node.span,
            kind: self.label_of(node),
            name: declared,
            value: 0,
            expected: style.description().to_owned(),
        })
    }

    fn declared(&self, node: &SyntaxNode) -> Option<String> {
        let name = &self.keys.name;
        if !name.is_empty() && child_of(node, name).is_some() {
            return Some(name_of(node, name));
        }
        assigned_name(node)
    }

    fn is_type_alias(&self, node: &SyntaxNode) -> bool {
        let [_, assign, value] = node.children.as_slice() else {
            return false;
        };
        node.children.len() == ASSIGNMENT_PARTS
            && is_assign(assign)
            && self.type_alias.is_match(&text_of(value))
    }

    fn report(&self, violation: &Violation) -> RuleMatch {
        RuleMatch::at(
            violation.span,
            self.message
                .replace("{kind}", &violation.kind)
                .replace("{name}", &violation.name)
                .replace("{value}", &violation.value.to_string())
                .replace("{max}", &self.max.to_string())
                .replace("{expected}", &violation.expected),
        )
    }
}

impl RuleCheck for MetricCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        let callbacks = if self.keys.exempt_callbacks { super::callback_names(root) } else { BTreeSet::new() };
        self.collect(root, false, &mut Vec::new(), &callbacks, &mut found);
        found
    }
}

fn invalid(reason: &str) -> RuleConfigurationError {
    RuleConfigurationError::new(reason.to_owned())
}

fn pairs_of(body: &str) -> Result<BTreeMap<String, String>, RuleConfigurationError> {
    body.split(';')
        .map(|pair| {
            pair.trim()
                .split_once('=')
                .map(|(key, value)| (key.trim().to_owned(), value.trim().to_owned()))
                .ok_or_else(|| invalid("metric rule body has a part without '='"))
        })
        .collect()
}

fn targets_of(nodes: &str) -> Result<Vec<Target>, RuleConfigurationError> {
    nodes
        .split(',')
        .map(|entry| {
            let (kind, style) = match entry.trim().split_once(':') {
                Some((kind, key)) => (kind, Some(key)),
                None => (entry.trim(), None),
            };
            let style = style
                .map(|key| NameStyle::by_key(key).ok_or_else(|| invalid("metric rule names an unknown style")))
                .transpose()?;
            Ok(Target { kind: kind.to_owned(), style })
        })
        .collect()
}

fn keys_of(pairs: &BTreeMap<String, String>) -> Keys {
    let get = |key: &str| pairs.get(key).map_or("", String::as_str);
    Keys {
        name: get("name").to_owned(),
        parameter_paths: paths(get("path")),
        receivers: set(get("receivers")),
        skip_after: set(get("skip-after")),
        nested: set(get("nested")),
        decisions: set(get("decisions")),
        exempt: paths(get("exempt")),
        exempt_names: set(get("exempt-names")),
        exempt_modifiers: set(get("exempt-modifiers")),
        exempt_inherited_modifiers: set(get("exempt-inherited-modifiers")),
        exempt_type_aliases: get("exempt-type-aliases") == "true",
        exempt_callbacks: get("exempt-callbacks") == "true",
        labels: labels(get("labels")),
    }
}

/// The `kind:label` pairs of a `labels` key, separated by `|`.
fn labels(value: &str) -> BTreeMap<String, String> {
    value
        .split('|')
        .filter_map(|pair| pair.split_once(':'))
        .map(|(kind, label)| (kind.trim().to_owned(), label.trim().to_owned()))
        .collect()
}

fn paths(value: &str) -> Vec<Vec<String>> {
    if value.is_empty() {
        return Vec::new();
    }
    value
        .split('|')
        .map(|alternative| alternative.split('/').map(str::to_owned).collect())
        .collect()
}

fn set(value: &str) -> BTreeSet<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The `depth`th nearest ancestor, the nearest first.
fn nearest<'a>(ancestors: &[&'a SyntaxNode], depth: usize) -> Option<&'a SyntaxNode> {
    ancestors.iter().rev().nth(depth).copied()
}

/// A function is a method when its parent is a class body; nested scopes start afresh.
fn in_class_body(node: &SyntaxNode, method: bool) -> bool {
    match node.kind.as_str() {
        "classdef" => true,
        "funcdef" | "lambdef" => false,
        _ => method,
    }
}

fn is_token(node: &SyntaxNode) -> bool {
    node.fields.contains_key(TEXT)
}

fn text_of(node: &SyntaxNode) -> String {
    if is_token(node) {
        return node.fields.get(TEXT).cloned().unwrap_or_default();
    }
    node.children.iter().map(text_of).collect()
}

fn child_of<'a>(node: &'a SyntaxNode, kinds: &str) -> Option<&'a SyntaxNode> {
    node.children
        .iter()
        .find(|child| kinds.split('|').any(|kind| kind == child.kind))
}

fn name_of(node: &SyntaxNode, kind: &str) -> String {
    if kind.is_empty() {
        return String::new();
    }
    child_of(node, kind).map(own_text).unwrap_or_default()
}

/// The text of a name node without the attributes and modifiers that a declaration head holds.
fn own_text(node: &SyntaxNode) -> String {
    if is_token(node) {
        return text_of(node);
    }
    node.children
        .iter()
        .filter(|child| !matches!(child.kind.as_str(), "declaration_modifiers" | "attributes"))
        .map(text_of)
        .collect()
}

/// Whether the head of the declaration `node` (`…_head`) has one of `modifiers`.
fn has_modifier(node: &SyntaxNode, modifiers: &BTreeSet<String>) -> bool {
    !modifiers.is_empty()
        && node
            .children
            .iter()
            .filter(|child| child.kind.ends_with("_head"))
            .filter_map(|head| child_of(head, "declaration_modifiers"))
            .any(|all| holds_token(all, modifiers))
}

fn holds_token(node: &SyntaxNode, texts: &BTreeSet<String>) -> bool {
    if is_token(node) {
        return texts.contains(&text_of(node));
    }
    node.children.iter().any(|child| holds_token(child, texts))
}

/// The nodes at `path` below `node`, leaving out an item whose previous sibling is a token of
/// `skip_after` (the `*` and `**` that mark a variadic parameter).
fn items_of<'a>(node: &'a SyntaxNode, path: &[String], skip_after: &BTreeSet<String>) -> Vec<&'a SyntaxNode> {
    let Some((last, containers)) = path.split_last() else {
        return Vec::new();
    };
    let mut current = vec![node];
    for kind in containers {
        current = current
            .into_iter()
            .flat_map(|parent| parent.children.iter().filter(move |child| &child.kind == kind))
            .collect();
    }
    current
        .into_iter()
        .flat_map(|container| {
            container.children.iter().enumerate().filter_map(move |(at, child)| {
                let marked = at > 0
                    && is_token(&container.children[at - 1])
                    && skip_after.contains(&text_of(&container.children[at - 1]));
                (&child.kind == last && !marked).then_some(child)
            })
        })
        .collect()
}

fn is_assign(node: &SyntaxNode) -> bool {
    is_token(node) && text_of(node) == ASSIGN
}

fn assigned_name(node: &SyntaxNode) -> Option<String> {
    if node.children.len() < 2 || !is_assign(&node.children[1]) {
        return None;
    }
    let target = text_of(&node.children[0]);
    let mut chars = target.chars();
    let valid = chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_');
    valid.then_some(target)
}

fn skipped(name: &str) -> bool {
    let Some(first) = name.chars().next() else {
        return true;
    };
    let operator = !first.is_alphabetic() && first != '_' && first != BACKTICK;
    let dunder = name.len() > 1 && name.starts_with("__") && name.ends_with("__");
    operator || dunder || name.trim_start_matches('_').is_empty()
}
