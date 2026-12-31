//! The allow-list guards of Kotlin: an `if` that leaves unless a value is in a constant
//! collection, and a `require` or `check` of the same; the value counts as clean after them.

use ward_analysis_engine::domain::regex::Builtin;
use super::equality::{asserted, fixed};
use super::file_types::FileTypes;
use super::syntax::{child, children, contains, unwrap};
use std::rc::Rc;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

static NOT_CONTAINS: LazyLock<Builtin> = LazyLock::new(|| regex(r"^! (\w+) \. contains \( (\w+) \)$"));
static NOT_IN: LazyLock<Builtin> = LazyLock::new(|| regex(r"^(\w+) !in (\w+)$"));
static NEGATED_IN: LazyLock<Builtin> = LazyLock::new(|| regex(r"^! \( (\w+) in (\w+) \)$"));
static CONTAINS: LazyLock<Builtin> = LazyLock::new(|| regex(r"^(\w+) \. contains \( (\w+) \)$"));
static IN: LazyLock<Builtin> = LazyLock::new(|| regex(r"^(\w+) in (\w+)$"));
static REQUIRE: LazyLock<Builtin> =
    LazyLock::new(|| regex(r"^(?:require|check) \( (.*?)(?: , .*?)? \)(?: \{.*\})?$"));

fn regex(source: &str) -> Builtin {
    Builtin::new(source)
}

/// A name that a guard lets through: listed in a collection, or equal to a literal.
pub(super) struct Guarded {
    pub(super) name: String,
    pub(super) equality: bool,
}

impl Guarded {
    fn listed(name: String) -> Self {
        Self { name, equality: false }
    }

    fn equal(name: String) -> Self {
        Self { name, equality: true }
    }
}

/// The guards over the allow-list collections of a file.
pub(super) struct AllowListGuards {
    file: Rc<FileTypes>,
}

impl AllowListGuards {
    pub(super) const fn new(file: Rc<FileTypes>) -> Self {
        Self { file }
    }

    /// The value an `if` without `else` lets past, when its body leaves unless the value is listed or
    /// equal to a literal.
    pub(super) fn of_if(&self, condition: &SyntaxNode, then: &SyntaxNode) -> Option<Guarded> {
        if !exits(then) {
            return None;
        }
        let text = without_parentheses(&tokens(unwrap(condition))).join(" ");
        self.matched(&NOT_CONTAINS, &text, true)
            .or_else(|| self.matched(&NOT_IN, &text, false))
            .or_else(|| self.matched(&NEGATED_IN, &text, false))
            .map(Guarded::listed)
            .or_else(|| fixed(condition, false).map(Guarded::equal))
    }

    /// The value a `require` or `check` statement asserts is listed or equal to a literal.
    pub(super) fn of_check(&self, statement: &SyntaxNode) -> Option<Guarded> {
        // A `finally` or `catch` runs when the assertion fails, with the unchecked value.
        if self.file.own_asserts || self.file.tries.iter().any(|outer| contains(*outer, statement.span)) {
            return None;
        }
        self.listed(statement)
            .map(Guarded::listed)
            .or_else(|| fixed(asserted(statement).filter(|_| self.standard_at(statement.span))?, true).map(Guarded::equal))
    }

    /// Whether nothing the file shows can put another `require` or `check` in front of the
    /// standard one at `span`: an imported package or a supertype may declare one.
    fn standard_at(&self, span: Span) -> bool {
        !self.file.foreign_wildcard && !self.file.inheriting.iter().chain(&self.file.receiving).any(|outer| contains(*outer, span))
    }

    fn listed(&self, statement: &SyntaxNode) -> Option<String> {
        let call = REQUIRE.whole_captures(&tokens(statement).join(" "))?;
        let condition = call.text(1);
        self.matched(&CONTAINS, condition, true)
            .or_else(|| self.matched(&IN, condition, false))
    }

    fn matched(&self, pattern: &Builtin, text: &str, collection_first: bool) -> Option<String> {
        let found = pattern.whole_captures(text)?;
        let (value, collection) = if collection_first {
            (found.text(2), found.text(1))
        } else {
            (found.text(1), found.text(2))
        };
        self.file.allow_lists.contains(collection).then(|| value.to_owned())
    }
}

fn without_parentheses(tokens: &[String]) -> &[String] {
    if tokens.len() < 2 || tokens[0] != "(" {
        return tokens;
    }
    let mut depth = 0_i64;
    for (index, token) in tokens.iter().enumerate() {
        if token == "(" {
            depth += 1;
        } else if token == ")" {
            depth -= 1;
        }
        if depth == 0 {
            return if index == tokens.len() - 1 { &tokens[1..index] } else { tokens };
        }
    }
    tokens
}

fn exits(body: &SyntaxNode) -> bool {
    let Some(block) = child(body, "block") else {
        return exits_statement(body);
    };
    let all = child(block, "statements").map_or_else(Vec::new, |list| children(list, "statement"));
    all.last().is_some_and(|last| exits_statement(last))
}

fn exits_statement(statement: &SyntaxNode) -> bool {
    tokens(statement)
        .first()
        .is_some_and(|first| first == "throw" || first == "return" || first.starts_with("return@"))
}

/// The non-blank tokens under `node`, in order.
fn tokens(node: &SyntaxNode) -> Vec<String> {
    let mut found = Vec::new();
    collect(node, &mut found);
    found
}

fn collect(node: &SyntaxNode, found: &mut Vec<String>) {
    if node.children.is_empty() {
        let text = node.fields.get("text").map_or("", |text| text.trim());
        if !text.is_empty() {
            found.push(text.to_owned());
        }
        return;
    }
    node.children.iter().for_each(|child| collect(child, found));
}
