//! Guards that reject a value unless a final collection field contains it: after such an `if`
//! the value is one of the listed ones, which the flow records as a clean write and a mark.

use super::fields::Field;
use super::syntax::{all_of, is_logical, parts, text, unwrap};
use std::collections::HashSet;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{FlowSite, FlowSiteKind, Span, SyntaxNode, VariableAccess};
use ward_analysis_engine::domain::regex::JavaRegex;

const NOT_PARTS: usize = 2;
pub(super) const NAME: &str = "<allow-listed>";

fn regex(source: &str) -> JavaRegex {
    JavaRegex::new(source).unwrap_or_else(|error| panic!("invalid built-in pattern: {error}"))
}

static COLLECTION: LazyLock<JavaRegex> = LazyLock::new(|| {
    regex(
        r"^(?:Set|List|Collection|SortedSet|NavigableSet|EnumSet|HashSet|LinkedHashSet|TreeSet|ArrayList|ImmutableSet|ImmutableList)(?:<.*>)?$",
    )
});
const LITERAL: &str = r#""(?:[^"\\]|\\.)*""#;
const NAME_PATTERN: &str = r"[A-Za-z_$][\w$]*";

/// `"a".equals(v)`, `"a".equalsIgnoreCase(v)` and `v.equals("a")`: the value is that constant.
static EQUALS: LazyLock<JavaRegex> = LazyLock::new(|| {
    regex(&format!(
        r"^(?:{LITERAL}\.equals(?:IgnoreCase)?\(({NAME_PATTERN})\)|({NAME_PATTERN})\.equals(?:IgnoreCase)?\({LITERAL}\))$"
    ))
});
/// `Set.of("a", "b").contains(v)`: the value is one of the constants.
static LISTED: LazyLock<JavaRegex> = LazyLock::new(|| {
    regex(&format!(
        r"^(?:Set|List|Arrays)\.(?:of|asList)\({LITERAL}(?:,{LITERAL})*\)\.contains\(({NAME_PATTERN})\)$"
    ))
});
static CONTAINS: LazyLock<JavaRegex> = LazyLock::new(|| {
    regex(&format!(r"^({NAME_PATTERN})\.contains\(({NAME_PATTERN})\)$"))
});

/// The labels of a `switch` clause that are all string constants: `case"a":` or `case"a","b"->`.
static CONSTANT_LABELS: LazyLock<JavaRegex> = LazyLock::new(|| {
    regex(&format!(r"^(?:case{LITERAL}(?:,{LITERAL})*(?::|->))+$"))
});

/// Whether the labels written in `labels` are only string constants, so a value that reaches the
/// clause is one of them.
pub(super) fn constant_labels(labels: &str) -> bool {
    CONSTANT_LABELS.is_whole_match(labels)
}

/// The final collection fields with an initializer.
pub(super) struct Guards {
    allow_lists: HashSet<String>,
}

impl Guards {
    pub(super) fn new(fields: &[Field]) -> Self {
        let allow_lists = fields
            .iter()
            .filter(|f| {
                f.is_final && f.initializer.is_some() && COLLECTION.is_whole_match(&f.type_name)
            })
            .map(|f| f.name.clone())
            .collect();
        Self { allow_lists }
    }

    /// The value a guard `if (!list.contains(value)) exit` checks, or the value that a condition
    /// made only of negated checks against constants fixes when it is false.
    pub(super) fn guarded(
        &self,
        condition: &SyntaxNode,
        then: &SyntaxNode,
        local: &dyn Fn(&str) -> bool,
    ) -> Option<String> {
        let value = self.fixed(condition, false, local)?;
        (local(&value) && exits(then)).then_some(value)
    }

    /// The value that is one of a few constants wherever `condition` evaluates to `when`: a
    /// disjunction of checks against constants fixes it when true, and a conjunction of their
    /// negations when false. A conjunction fixes it when one conjunct does.
    pub(super) fn fixed(
        &self,
        condition: &SyntaxNode,
        when: bool,
        local: &dyn Fn(&str) -> bool,
    ) -> Option<String> {
        let value = unwrap(condition);
        let inner = parts(value);
        if inner.len() == NOT_PARTS && text(inner[0]) == "!" {
            return self.fixed(inner[1], !when, local);
        }
        if !is_logical(value) {
            return if when { self.check(value, local) } else { None };
        }
        let and = text(inner[1]) == "&&";
        let (left, right) = (
            self.fixed(inner[0], when, local),
            self.fixed(inner[2], when, local),
        );
        if and == when {
            left.or(right)
        } else {
            left.zip(right).filter(|(a, b)| a == b).map(|(a, _)| a)
        }
    }

    /// The value that `check`, a call that is true, restricts to constants.
    fn check(&self, check: &SyntaxNode, local: &dyn Fn(&str) -> bool) -> Option<String> {
        let written = text(check);
        if let Some(found) = EQUALS.captures(&written) {
            let name = if found.text(1).is_empty() { found.text(2) } else { found.text(1) };
            return Some(name.to_owned());
        }
        if let Some(found) = LISTED.captures(&written) {
            return Some(found.text(1).to_owned());
        }
        let found = CONTAINS.captures(&written)?;
        let (collection, value) = (found.text(1), found.text(2));
        (self.allow_lists.contains(collection) && !local(collection)).then(|| value.to_owned())
    }
}

/// The accesses and the mark for a value that passed a guard.
pub(super) fn mark(clean: &[VariableAccess], name: &str, span: Span) -> Vec<FlowSite> {
    if clean.is_empty() {
        return Vec::new();
    }
    vec![FlowSite {
        kind: FlowSiteKind::Call,
        name: NAME.to_owned(),
        qualifier: name.to_owned(),
        receiver_type: None,
        annotations: Vec::new(),
        arguments: Vec::new(),
        span,
    }]
}

fn exits(statement: &SyntaxNode) -> bool {
    let inner = parts(statement);
    let Some(first) = inner.first() else {
        return false;
    };
    if first.kind != "block" {
        let written = text(first);
        return written == "throw" || written == "return";
    }
    let statements = all_of(&parts(first), "blockStatement");
    let Some(last) = statements.last().and_then(|s| parts(s).first().copied()) else {
        return false;
    };
    last.kind == "statement" && exits(last)
}
