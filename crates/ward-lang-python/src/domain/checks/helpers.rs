//! Readers of definitions, signatures, bindings and decorators that several checks share.
use super::bodies::{child, own_scope};
use super::shapes::top_level_arguments;
use super::support::{Pattern, java_pattern};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{COMMENT_KIND, Visit, leaf_text, text, visits};

/// The nodes of the given kinds, each with its ancestors.
#[must_use]
pub fn of_kinds<'t>(root: &'t SyntaxNode, kinds: &[&str]) -> Vec<Visit<'t>> {
    visits(root, &|kind| kinds.contains(&kind))
}

/// The node under a chain of single-child rule nodes.
#[must_use]
pub fn unwrap_any(node: &SyntaxNode) -> &SyntaxNode {
    let mut current = node;
    while current.children.len() == 1 {
        current = &current.children[0];
    }
    current
}

/// Whether `text(node)` is `word`, told without building the text.
#[must_use]
pub fn spells(node: &SyntaxNode, word: &str) -> bool {
    after_text(node, word).is_some_and(str::is_empty)
}

/// What is left of `word` after the text of `node`, or `None` when the word does not start with it.
fn after_text<'w>(node: &SyntaxNode, word: &'w str) -> Option<&'w str> {
    if node.children.is_empty() {
        let token = node.kind != COMMENT_KIND;
        return if token { word.strip_prefix(leaf_text(node)) } else { Some(word) };
    }
    node.children.iter().try_fold(word, |rest, child| after_text(child, rest))
}

/// Whether `node` is a token whose text is `word`.
#[must_use]
pub fn is_token(node: &SyntaxNode, word: &str) -> bool {
    node.children.is_empty() && spells(node, word)
}

/// The token leaves below `node`, like `leaves`, one at a time.
pub(super) fn token_leaves(node: &SyntaxNode) -> impl Iterator<Item = &SyntaxNode> {
    let mut pending = vec![node];
    std::iter::from_fn(move || {
        while let Some(next) = pending.pop() {
            if !next.children.is_empty() {
                pending.extend(next.children.iter().rev());
            } else if next.fields.contains_key("text") && next.kind != COMMENT_KIND {
                return Some(next);
            }
        }
        None
    })
}

// ---- module definitions ----

/// The functions and classes defined once at module level, by name.
#[must_use]
pub fn module_definitions(root: &SyntaxNode) -> HashMap<String, &SyntaxNode> {
    let mut found = HashMap::new();
    let mut repeated = HashSet::new();
    add_definitions(root, &mut found, &mut repeated);
    repeated.iter().for_each(|name| {
        found.remove(name);
    });
    found
}

/// The definitions that stand under module level statements only.
fn add_definitions<'t>(node: &'t SyntaxNode, found: &mut HashMap<String, &'t SyntaxNode>, repeated: &mut HashSet<String>) {
    const WRAPPERS: [&str; 3] = ["file_input", "stmt", "compound_stmt"];
    if matches!(node.kind.as_str(), "funcdef" | "classdef") {
        if let Some(name) = defined_name(node)
            && found.insert(name.clone(), node).is_some()
        {
            repeated.insert(name);
        }
    } else if WRAPPERS.contains(&node.kind.as_str()) {
        for child in &node.children {
            add_definitions(child, found, repeated);
        }
    }
}

/// The text of the `name` child of a definition.
#[must_use]
pub fn defined_name(definition: &SyntaxNode) -> Option<String> {
    child(definition, "name").map(text)
}

/// Whether a class definition has a base list.
#[must_use]
pub fn has_bases(class: &SyntaxNode) -> bool {
    class.children.iter().any(|c| spells(c, "("))
}

static IDENTIFIER: Pattern = Pattern::new(|| java_pattern("[A-Za-z_]\\w*"));

/// The only base of a class, when it is a plain name.
#[must_use]
pub fn single_base(class: &SyntaxNode) -> Option<String> {
    let parts = &class.children;
    let open = (0..parts.len().saturating_sub(1)).find(|&index| spells(&parts[index], "("))?;
    let inside = text(&parts[open + 1]);
    IDENTIFIER.is_whole_match(&inside).then_some(inside)
}

/// The one method called `name` below a class, when there is exactly one.
#[must_use]
pub fn method<'t>(class: &'t SyntaxNode, name: &str) -> Option<&'t SyntaxNode> {
    let found: Vec<&SyntaxNode> = of_kinds(class, &["funcdef"])
        .into_iter()
        .map(|v| v.node)
        .filter(|f| defined_name(f).as_deref() == Some(name))
        .collect();
    (found.len() == 1).then(|| found[0])
}

// ---- exceptions ----

const ALIASES: [(&str, &str); 2] = [("EnvironmentError", "OSError"), ("IOError", "OSError")];

static BUILTIN_PARENTS: LazyLock<HashMap<&'static str, Vec<&'static str>>> = LazyLock::new(|| {
    let mut parents: HashMap<&str, Vec<&str>> = HashMap::new();
    parents.insert("BaseException", vec![]);
    let groups: [(&str, &[&str]); 14] = [
        (
            "BaseException",
            &[
                "BaseExceptionGroup",
                "GeneratorExit",
                "KeyboardInterrupt",
                "SystemExit",
                "Exception",
            ],
        ),
        (
            "Exception",
            &[
                "ArithmeticError",
                "AssertionError",
                "AttributeError",
                "BufferError",
                "EOFError",
                "ImportError",
                "LookupError",
                "MemoryError",
                "NameError",
                "OSError",
                "ReferenceError",
                "RuntimeError",
                "StopAsyncIteration",
                "StopIteration",
                "SyntaxError",
                "SystemError",
                "TypeError",
                "ValueError",
                "Warning",
            ],
        ),
        (
            "ArithmeticError",
            &["FloatingPointError", "OverflowError", "ZeroDivisionError"],
        ),
        ("ImportError", &["ModuleNotFoundError"]),
        ("LookupError", &["IndexError", "KeyError"]),
        ("NameError", &["UnboundLocalError"]),
        (
            "OSError",
            &[
                "BlockingIOError",
                "ChildProcessError",
                "ConnectionError",
                "FileExistsError",
                "FileNotFoundError",
                "InterruptedError",
                "IsADirectoryError",
                "NotADirectoryError",
                "PermissionError",
                "ProcessLookupError",
                "TimeoutError",
            ],
        ),
        (
            "ConnectionError",
            &[
                "BrokenPipeError",
                "ConnectionAbortedError",
                "ConnectionRefusedError",
                "ConnectionResetError",
            ],
        ),
        (
            "RuntimeError",
            &[
                "NotImplementedError",
                "PythonFinalizationError",
                "RecursionError",
            ],
        ),
        ("SyntaxError", &["IndentationError"]),
        ("IndentationError", &["TabError"]),
        ("ValueError", &["UnicodeError"]),
        (
            "UnicodeError",
            &[
                "UnicodeDecodeError",
                "UnicodeEncodeError",
                "UnicodeTranslateError",
            ],
        ),
        (
            "Warning",
            &[
                "BytesWarning",
                "DeprecationWarning",
                "EncodingWarning",
                "FutureWarning",
                "ImportWarning",
                "PendingDeprecationWarning",
                "ResourceWarning",
                "RuntimeWarning",
                "SyntaxWarning",
                "UnicodeWarning",
                "UserWarning",
            ],
        ),
    ];
    for (base, names) in &groups {
        for name in *names {
            parents.insert(name, vec![base]);
        }
    }
    parents.insert("ExceptionGroup", vec!["BaseExceptionGroup", "Exception"]);
    parents
});

/// The name an exception alias stands for.
#[must_use]
pub fn canonical(name: &str) -> String {
    ALIASES
        .iter()
        .find(|(alias, _)| *alias == name)
        .map_or(name, |(_, target)| *target)
        .to_owned()
}

fn parents_of(name: &str, module_bases: &BTreeMap<String, Vec<String>>) -> Vec<String> {
    module_bases.get(name).cloned().unwrap_or_else(|| {
        BUILTIN_PARENTS
            .get(name)
            .map(|list| list.iter().map(|s| (*s).to_owned()).collect())
            .unwrap_or_default()
    })
}

/// Every class `name` derives from, through the built-in tree and the module's own classes.
#[must_use]
pub fn ancestors(name: &str, module_bases: &BTreeMap<String, Vec<String>>) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut pending: Vec<String> = parents_of(&canonical(name), module_bases);
    while let Some(next) = pending.pop() {
        let current = canonical(&next);
        if found.insert(current.clone()) {
            pending.extend(parents_of(&current, module_bases));
        }
    }
    found
}

// ---- argument lists and signatures ----

fn quote_after(quote: Option<char>, c: char) -> Option<char> {
    match quote {
        Some(open) => (c != open).then_some(open),
        None => (c == '\'' || c == '"').then_some(c),
    }
}

/// The comma-separated items of a parameter or argument list, brackets and quotes respected.
#[must_use]
pub fn split_list(source: &str) -> Vec<String> {
    let (mut items, mut current, mut depth, mut quote) = (Vec::new(), String::new(), 0_i32, None);
    for c in source.chars() {
        if quote.is_none() && c == ',' && depth == 0 {
            push_item(&mut items, &mut current);
        } else {
            current.push(c);
            quote = quote_after(quote, c);
            if quote.is_none() {
                depth += match c {
                    '[' | '(' | '{' => 1,
                    ']' | ')' | '}' => -1,
                    _ => 0,
                };
            }
        }
    }
    push_item(&mut items, &mut current);
    items
}

fn push_item(items: &mut Vec<String>, current: &mut String) {
    let item = current.trim();
    if !item.is_empty() {
        items.push(item.to_owned());
    }
    current.clear();
}

/// A parameter: its name and whether it has a default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Param {
    /// The name, empty when the item does not start with one.
    pub name: String,
    /// Whether the item holds `=`.
    pub has_default: bool,
}

/// The parameters of a method.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MethodSignature {
    /// The parameters that can be passed by position.
    pub positional: Vec<Param>,
    /// The parameters after `*`.
    pub keyword_only: Vec<Param>,
    /// Whether `*args` is declared.
    pub varargs: bool,
    /// Whether `**kwargs` is declared.
    pub kwargs: bool,
}

fn param(item: &str) -> Param {
    let name: String = item
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    Param {
        name,
        has_default: item.contains('='),
    }
}

impl MethodSignature {
    /// The signature of a `funcdef` node.
    #[must_use]
    pub fn of(function: &SyntaxNode) -> Option<Self> {
        child(function, "parameters").map(|parameters| Self::parse(&text(parameters)))
    }

    /// The signature a parameter list (with its parentheses) spells.
    #[must_use]
    pub fn parse(parameters: &str) -> Self {
        let inside = if parameters.len() >= 2 {
            &parameters[1..parameters.len() - 1]
        } else {
            ""
        };
        let mut signature = Self {
            positional: Vec::new(),
            keyword_only: Vec::new(),
            varargs: false,
            kwargs: false,
        };
        let mut after_star = false;
        for item in split_list(inside) {
            if item == "/" {
                continue;
            }
            if item.starts_with("**") {
                signature.kwargs = true;
            } else if item.starts_with('*') {
                after_star = true;
                signature.varargs = signature.varargs || item.len() > 1;
            } else if after_star {
                signature.keyword_only.push(param(&item));
            } else {
                signature.positional.push(param(&item));
            }
        }
        signature
    }

    /// The names of the positional parameters.
    #[must_use]
    pub fn positional_names(&self) -> Vec<&str> {
        self.positional.iter().map(|p| p.name.as_str()).collect()
    }
}

// ---- bindings ----

/// The targets of the `=` chain of an assignment statement.
#[must_use]
pub fn binding_targets(statement: &SyntaxNode) -> Vec<&SyntaxNode> {
    let parts = &statement.children;
    let mut found: Vec<&SyntaxNode> = (0..parts.len().saturating_sub(1))
        .filter(|&index| is_token(&parts[index + 1], "="))
        .map(|index| &parts[index])
        .collect();
    if parts.len() == 2
        && parts[1].kind == "annassign"
        && parts[1].children.iter().any(|c| is_token(c, "="))
    {
        found.push(&parts[0]);
    }
    found
}

/// The value of an assignment statement.
#[must_use]
pub fn binding_value(statement: &SyntaxNode) -> &SyntaxNode {
    let last = &statement.children[statement.children.len() - 1];
    if last.kind == "annassign" {
        &last.children[last.children.len() - 1]
    } else {
        last
    }
}

/// The name a target spells when it is only a `NAME` token.
#[must_use]
pub fn bare_name(target: &SyntaxNode) -> Option<String> {
    let leaf = unwrap_any(target);
    (leaf.kind == "NAME").then(|| text(leaf))
}

/// The values assigned to `name` directly in the body of `scope`.
#[must_use]
pub fn values_of<'t>(scope: &'t SyntaxNode, name: &str) -> Vec<&'t SyntaxNode> {
    let mut values = Vec::new();
    for statement in own_scope(scope, &["expr_stmt"]) {
        for target in binding_targets(statement) {
            if bare_name(target).as_deref() == Some(name) {
                values.push(binding_value(statement));
            }
        }
    }
    values
}

// ---- decorators ----

/// The names of the decorators of a `decorated` node.
#[must_use]
pub fn decorator_names(decorated: &SyntaxNode) -> Vec<String> {
    own_scope(decorated, &["decorator"])
        .into_iter()
        .map(|d| {
            let source = text(d);
            let name = source.strip_prefix('@').unwrap_or(&source);
            name.split(|c: char| c.is_whitespace() || c == '(')
                .next()
                .unwrap_or_default()
                .to_owned()
        })
        .collect()
}

fn decorated_near<'t>(ancestors: &[&'t SyntaxNode]) -> Vec<&'t SyntaxNode> {
    let from = ancestors.len().saturating_sub(2);
    ancestors[from..]
        .iter()
        .filter(|n| n.kind == "decorated")
        .copied()
        .collect()
}

/// The names of the decorators of the function with these ancestors, as written.
#[must_use]
pub fn decorator_names_near(ancestors: &[&SyntaxNode]) -> Vec<String> {
    decorated_near(ancestors)
        .iter()
        .flat_map(|n| decorator_names(n))
        .collect()
}

fn last_segment(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

/// Whether the function with these ancestors is decorated with `name`, qualified or not.
#[must_use]
pub fn decorated_with(ancestors: &[&SyntaxNode], name: &str) -> bool {
    decorated_near(ancestors)
        .iter()
        .flat_map(|n| decorator_names(n))
        .any(|decorator| last_segment(&decorator) == name)
}

/// Whether the function is a `staticmethod` or `classmethod`.
#[must_use]
pub fn exempt_decorator(ancestors: &[&SyntaxNode]) -> bool {
    decorated_near(ancestors)
        .iter()
        .flat_map(|n| decorator_names(n))
        .any(|d| {
            let lower = d.to_lowercase();
            lower == "staticmethod"
                || lower == "classmethod"
                || last_segment(&d) == "staticmethod"
                || last_segment(&d) == "classmethod"
        })
}

/// Whether the function is a property getter, setter or deleter.
#[must_use]
pub fn property_accessor(ancestors: &[&SyntaxNode]) -> bool {
    decorated_near(ancestors)
        .iter()
        .flat_map(|n| decorator_names(n))
        .any(|name| {
            name == "property"
                || (name.len() > 1
                    && [".setter", ".getter", ".deleter"]
                    .iter()
                    .any(|s| name.ends_with(s)))
        })
}

/// The arguments of a call text, brackets respected.
#[must_use]
pub fn arguments_of(call_text: &str) -> Vec<String> {
    let open = call_text.find('(');
    let close = call_text.rfind(')');
    match (open, close) {
        (Some(o), Some(c)) if c > o => top_level_arguments(&call_text[o + 1..c]),
        _ => Vec::new(),
    }
}
