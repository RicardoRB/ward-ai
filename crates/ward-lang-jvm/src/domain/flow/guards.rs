//! Guards that fix a value to a few constants: after `if (!list.contains(value)) exit`, and in the
//! branch where `"a".equals(value) || "b".equals(value)` holds, the value is one of the listed
//! ones, which the flow records as a clean write (and, after an exiting `if`, a mark).

use ward_analysis_engine::domain::regex::Builtin;
use super::fields::Field;
use super::syntax::{all_of, is_logical, parts, text, unwrap};
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{FlowSite, FlowSiteKind, Span, SyntaxNode, VariableAccess};

const NOT_PARTS: usize = 2;
pub(super) const NAME: &str = "<allow-listed>";

fn regex(source: &str) -> Builtin {
    Builtin::new(source)
}

static COLLECTION: LazyLock<Builtin> = LazyLock::new(|| {
    regex(
        r"^(?:Set|List|Collection|SortedSet|NavigableSet|EnumSet|HashSet|LinkedHashSet|TreeSet|ArrayList|ImmutableSet|ImmutableList)(?:<.*>)?$",
    )
});
const LITERAL: &str = r#""(?:[^"\\]|\\.)*""#;
const NAME_PATTERN: &str = r"[A-Za-z_$][\w$]*";
const PATH: &str = r"[A-Za-z_$][\w$]*(?:\.[A-Za-z_$][\w$]*)*";

/// `a.equals(b)` and `a.equalsIgnoreCase(b)` between two literals, names or qualified names.
static EQUALS: LazyLock<Builtin> = LazyLock::new(|| {
    regex(&format!(
        r"^((?:{LITERAL}|{PATH}))\.equals(?:IgnoreCase)?\(((?:{LITERAL}|{PATH}))\)$"
    ))
});
/// `Set.of("a", B).contains(v)`: the arguments are checked one by one.
static LISTED: LazyLock<Builtin> = LazyLock::new(|| {
    regex(&format!(
        r"^(?:Set|List|Arrays)\.(?:of|asList)\((.*)\)\.contains\(({NAME_PATTERN})\)$"
    ))
});
static ITEM: LazyLock<Builtin> = LazyLock::new(|| regex(&format!("{LITERAL}|{PATH}")));
static STRING: LazyLock<Builtin> = LazyLock::new(|| regex(&format!("^{LITERAL}$")));
static NAME_ONLY: LazyLock<Builtin> = LazyLock::new(|| regex(&format!("^{NAME_PATTERN}$")));
static CONTAINS: LazyLock<Builtin> =
    LazyLock::new(|| regex(&format!(r"^({NAME_PATTERN})\.contains\(({NAME_PATTERN})\)$")));
/// A `case` label that is a constant a string can be: a string literal, or a name that is a constant or an
/// enum constant.
static LABEL: LazyLock<Builtin> = LazyLock::new(|| {
    regex(&format!(
        r"^(?:{LITERAL}|{PATH})$"
    ))
});

/// Whether every label of a `switch` clause is a constant, so a value that reaches the clause is
/// one of the constants: no `default`, no `null`, no pattern and no guard.
pub(super) fn constant_clause(clause: &SyntaxNode) -> bool {
    let labels: Vec<&SyntaxNode> = parts(clause)
        .into_iter()
        .take_while(|part| part.kind != "switchRuleOutcome" && part.kind != "blockStatement")
        .collect();
    if clause.kind != "switchBlockStatementGroup" {
        return constant_label(&labels);
    }
    let written = all_of(&labels, "switchLabel");
    !written.is_empty() && written.iter().all(|label| constant_label(&parts(label)))
}

fn constant_label(label: &[&SyntaxNode]) -> bool {
    let [case, rest @ ..] = label else {
        return false;
    };
    text(case) == "case"
        && !rest.is_empty()
        && rest.iter().all(|part| match part.kind.as_str() {
            "expression" => constant_expression(part),
            "expressionList" => parts(part).iter().all(|item| {
                text(item) == "," || (item.kind == "expression" && constant_expression(item))
            }),
            _ => matches!(text(part).as_str(), ":" | "->"),
        })
}

fn constant_expression(expression: &SyntaxNode) -> bool {
    let written = text(expression);
    written != "null" && LABEL.is_whole_match(&written)
}

/// The names `Type.NAME` of the `final String` fields of `type_name` that hold a literal.
pub(super) fn string_constants(type_name: &str, fields: &[Field]) -> Vec<String> {
    fields
        .iter()
        .filter(|field| is_string_constant(field))
        .map(|field| format!("{type_name}.{}", field.name))
        .collect()
}

fn is_string_constant(field: &Field) -> bool {
    field.is_final
        && field.type_name == "String"
        && field
            .initializer
            .as_ref()
            .is_some_and(|init| STRING.is_whole_match(&text(init)))
}

/// The final collection fields with an initializer and the string constants a check can compare
/// with. They are the same for every body of a type, which share one value.
#[derive(Clone)]
pub(super) struct Guards {
    allow_lists: HashSet<String>,
    constants: HashSet<String>,
    qualified: Rc<HashSet<String>>,
}

impl Guards {
    /// The guards outside every type; `qualified` holds the `Type.NAME` constants of every type of
    /// the file.
    pub(super) fn outside_types(qualified: HashSet<String>) -> Self {
        Self {
            allow_lists: HashSet::new(),
            constants: HashSet::new(),
            qualified: Rc::new(qualified),
        }
    }

    /// The guards of the bodies of a type that declares `fields`, inside a type with these guards.
    pub(super) fn of_type(&self, fields: &[Field]) -> Self {
        let mut guards = self.clone();
        for field in fields.iter().filter(|field| field.is_final) {
            if field.initializer.is_some() && COLLECTION.is_whole_match(&field.type_name) {
                guards.allow_lists.insert(field.name.clone());
            }
            if is_string_constant(field) {
                guards.constants.insert(field.name.clone());
            }
        }
        guards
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

    /// Whether `written` is a string literal or the name of a string constant.
    fn is_constant(&self, written: &str, local: &dyn Fn(&str) -> bool) -> bool {
        STRING.is_whole_match(written)
            || self.qualified.contains(written)
            || (self.constants.contains(written) && !local(written))
    }

    /// The value that `check`, a call that is true, restricts to constants.
    fn check(&self, check: &SyntaxNode, local: &dyn Fn(&str) -> bool) -> Option<String> {
        let written = text(check);
        if let Some(found) = EQUALS.captures(&written) {
            return self.equality(found.text(1), found.text(2), local);
        }
        if let Some(found) = LISTED.captures(&written) {
            return self.listed(found.text(1), found.text(2), local);
        }
        let found = CONTAINS.captures(&written)?;
        let (collection, value) = (found.text(1), found.text(2));
        (self.allow_lists.contains(collection) && !local(collection)).then(|| value.to_owned())
    }

    /// The side of `left.equals(right)` that is not a constant, when the other one is.
    fn equality(&self, left: &str, right: &str, local: &dyn Fn(&str) -> bool) -> Option<String> {
        match (self.is_constant(left, local), self.is_constant(right, local)) {
            (true, false) => Some(right),
            (false, true) => Some(left),
            _ => None,
        }
        .filter(|name| NAME_ONLY.is_whole_match(name))
        .map(str::to_owned)
    }

    /// The variable of `Set.of(items).contains(variable)` when every item is a constant.
    fn listed(&self, items: &str, variable: &str, local: &dyn Fn(&str) -> bool) -> Option<String> {
        let found = ITEM.captures_all(items);
        let joined: Vec<&str> = found.iter().map(|item| item.text(0)).collect();
        let constant = joined.iter().all(|item| self.is_constant(item, local));
        (joined.join(",") == items && constant && !self.is_constant(variable, local))
            .then(|| variable.to_owned())
    }
}

/// The accesses and the mark for a value that passed a guard.
pub(super) fn mark(clean: &[VariableAccess], name: &str, span: Span) -> Vec<FlowSite> {
    if clean.is_empty() {
        return Vec::new();
    }
    vec![FlowSite {
        kind: FlowSiteKind::Call,
        name: NAME.into(),
        qualifier: name.into(),
        receiver_type: None,
        annotations: Default::default(),
        arguments: Default::default(),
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
