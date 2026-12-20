//! Gives a name a clean value where the program has proved it safe, as `NodeGuards` and
//! `NodeAllowLists` do: a resolved path checked with `startsWith` against a base that ends with a
//! separator, the value of a lookup in a table of constants, and a value that an allow-list of
//! constants accepted.
//!
//! shortcut: only a bare name that a declaration of this body assigned the result of
//! `path.resolve`, `normalize`, `join` or `realpath` (or the same function imported by name, which
//! is read by its spelling), and a bare name assigned the whole lookup
//! `TABLE[key]` or `TABLE.get(key)`; a constant table is not proved to stay unmodified. The base of
//! a `startsWith` check ends with a separator only where the call shows it, so a constant base
//! declared with a trailing `/` elsewhere is not recognised.

use super::accesses::Scopes;
use super::null_checks::NullChecks;
use super::shapes::plain_site;
use super::syntax::{is_logical, statements, unwrap};
use crate::domain::syntax::{parts, text};
use std::collections::HashSet;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{ControlFlowBuilder, FlowSiteKind, Span, SyntaxNode};
use ward_analysis_engine::domain::regex::Builtin;

/// The capture group of the tested name in a list test.
const TESTED_NAME_GROUP: usize = 3;

const NAME: &str = "([A-Za-z_$][\\w$]*)";
const LITERAL: &str = "(?:'[^']*'|\"[^\"]*\"|-?\\d+(?:\\.\\d+)?)";
const GUARD: &str = "<allow-listed>";

fn list() -> String {
    format!("(\\[(?:{LITERAL}(?:,{LITERAL})*,?)?]|[A-Za-z_$][\\w$]*)")
}

static RESOLVED: LazyLock<Builtin> = LazyLock::new(|| {
    Builtin::new(&format!(
        "^(?:const|let|var){NAME}(?::[^=]+)?=(?:await)?(?:(?:path|fs)\\.)?(?:resolve|normalize|join|realpath|realpathSync)\\(.*"
    ))
});
static LOOKUP: LazyLock<Builtin> = LazyLock::new(|| {
    Builtin::new(&format!(
        "^(?:const|let|var){NAME}(?::[^=]+)?={NAME}(?:\\[[^\\],]+]|\\.get\\([^,]*\\));?$"
    ))
});
/// A base that ends with a path separator: `root + sep`, `root + '/'`, `'public/'` or `` `${root}/` ``.
/// Without it, `/srv/app` also admits the folder `/srv/app-private` next to it.
const BASE_WITH_SEPARATOR: &str = r#"(?:.+\+(?:(?:path\.)?sep|'[^']*[/\\]'|"[^"]*[/\\]")|'[^']*[/\\]'|"[^"]*[/\\]"|`[^`]*(?:[/\\]|\$\{(?:path\.)?sep\})`)"#;

static STARTS_WITH: LazyLock<Builtin> =
    LazyLock::new(|| Builtin::new(&format!("^{NAME}\\.startsWith\\({BASE_WITH_SEPARATOR}\\)$")));
static NOT_STARTS_WITH: LazyLock<Builtin> =
    LazyLock::new(|| Builtin::new(&format!("^!{NAME}\\.startsWith\\({BASE_WITH_SEPARATOR}\\)$")));
static LIST_TEST: LazyLock<Builtin> =
    LazyLock::new(|| Builtin::new(&format!("^(!?){}\\.(?:includes|has)\\({NAME}\\)$", list())));
static ALLOWED_TERNARY: LazyLock<Builtin> = LazyLock::new(|| {
    Builtin::new(&format!(
        "^(?:const|let|var){NAME}(?::[^=]+)?={}\\.(?:includes|has)\\(([A-Za-z_$][\\w$]*(?:\\.[\\w$]+|\\({LITERAL}?\\)|\\[-?\\d+])*)\\)\\?\\3:{LITERAL};?$",
        list()
    ))
});

/// The guards of one body and the null checks they share.
pub(super) struct Guards {
    tables: HashSet<String>,
    resolved: HashSet<String>,
    pub(super) null_checks: NullChecks,
}

impl Guards {
    /// The guards of a body in a file whose constant tables are `tables`.
    pub(super) fn new(tables: HashSet<String>) -> Self {
        Self {
            tables,
            resolved: HashSet::new(),
            null_checks: NullChecks::default(),
        }
    }

    /// Notes a declaration: a resolved path that a later check can prove, a value of a table.
    pub(super) fn declared(
        &mut self,
        statement: &SyntaxNode,
        flow: &mut ControlFlowBuilder,
        scopes: &Scopes,
    ) {
        let written = text(statement);
        if let Some(path) = RESOLVED.whole_captures(&written) {
            self.resolved.insert(path.text(1).to_owned());
        }
        if let Some(name) = self.ternary(&written) {
            clean(&name, after(statement.span), flow, scopes);
        }
        if let Some(lookup) = LOOKUP.whole_captures(&written)
            && self.tables.contains(lookup.text(2))
        {
            clean(lookup.text(1), after(statement.span), flow, scopes);
        }
        self.null_checks.assigned(&written);
    }

    /// Cleans the names that the condition proves safe, in the branch that holds.
    pub(super) fn inside(
        &self,
        condition: &SyntaxNode,
        flow: &mut ControlFlowBuilder,
        scopes: &Scopes,
    ) {
        let parts = conjuncts(condition);
        for part in &parts {
            if let Some(found) = STARTS_WITH.whole_captures(&text(part))
                && self.resolved.contains(found.text(1))
            {
                clean(found.text(1), condition.span, flow, scopes);
            }
        }
        for part in &parts {
            if let Some(name) = self.tested(part, false) {
                clean(&name, condition.span, flow, scopes);
            }
        }
    }

    /// Cleans the names past a branch that exits when the check fails.
    pub(super) fn past(
        &self,
        condition: &SyntaxNode,
        branch: &SyntaxNode,
        flow: &mut ControlFlowBuilder,
        scopes: &Scopes,
    ) {
        if !exits(branch) {
            return;
        }
        let span = after(branch.span);
        let parts = alternatives(condition);
        for part in &parts {
            if let Some(found) = NOT_STARTS_WITH.whole_captures(&text(part))
                && self.resolved.contains(found.text(1))
            {
                clean(found.text(1), span, flow, scopes);
            }
        }
        for part in &parts {
            if let Some(name) = self.tested(part, true) {
                guard(&name, span, flow, scopes);
            }
        }
        self.null_checks.checked(&parts, span, flow);
        self.null_checks.emptied(&parts, span, flow);
    }

    fn ternary(&self, statement: &str) -> Option<String> {
        let found = ALLOWED_TERNARY.whole_captures(statement)?;
        self.constant_list(found.text(2))
            .then(|| found.text(1).to_owned())
    }

    fn tested(&self, part: &SyntaxNode, negated: bool) -> Option<String> {
        let found = LIST_TEST.whole_captures(&text(part))?;
        (found.text(1).is_empty() != negated && self.constant_list(found.text(2)))
            .then(|| found.text(TESTED_NAME_GROUP).to_owned())
    }

    fn constant_list(&self, list: &str) -> bool {
        list.starts_with('[') || self.tables.contains(list)
    }
}

fn guard(name: &str, span: Span, flow: &mut ControlFlowBuilder, scopes: &Scopes) {
    let cleaned = scopes.clean(name, span);
    if !cleaned.is_empty() {
        let site = plain_site(FlowSiteKind::Call, GUARD, name, Vec::new(), span);
        flow.record(cleaned, vec![site]);
    }
}

/// Gives `name` a value that no statement makes at `span`.
pub(super) fn clean(name: &str, span: Span, flow: &mut ControlFlowBuilder, scopes: &Scopes) {
    let cleaned = scopes.clean(name, span);
    if !cleaned.is_empty() {
        flow.record(cleaned, Vec::new());
    }
}

/// The operands of the top-level `&&` of a condition.
pub(super) fn conjuncts(condition: &SyntaxNode) -> Vec<&SyntaxNode> {
    split(condition, "&&")
}

/// The operands of the top-level `||` of a condition.
pub(super) fn alternatives(condition: &SyntaxNode) -> Vec<&SyntaxNode> {
    split(condition, "||")
}

fn split<'t>(condition: &'t SyntaxNode, operator: &str) -> Vec<&'t SyntaxNode> {
    let value = unwrap(condition);
    if is_logical(value) {
        let inner = parts(value);
        if text(inner[1]) == operator {
            let mut found = split(inner[0], operator);
            found.extend(split(inner[2], operator));
            return found;
        }
    }
    vec![value]
}

fn exits(branch: &SyntaxNode) -> bool {
    let inner = parts(branch);
    let mut part = inner.first().copied().unwrap_or(branch);
    if part.kind == "block" {
        let Some(last) = statements(part).last().copied() else {
            return false;
        };
        let Some(first) = parts(last).first().copied() else {
            return false;
        };
        part = first;
    }
    matches!(part.kind.as_str(), "returnStatement" | "throwStatement")
}

/// A span just past a statement, which no statement contains.
pub(super) fn after(statement: Span) -> Span {
    Span::new(
        statement.end_line(),
        statement.end_column(),
        statement.end_line(),
        statement.end_column() + 1,
        statement.end_offset(),
        statement.end_offset() + 1,
    )
    .unwrap_or(statement)
}
