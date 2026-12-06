//! Guards that reject a value unless a final collection field contains it: after such an `if`
//! the value is one of the listed ones, which the flow records as a clean write and a mark.

use super::fields::Field;
use super::syntax::{all_of, parts, text, unwrap};
use std::collections::HashSet;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{FlowSite, FlowSiteKind, Span, SyntaxNode, VariableAccess};
use ward_analysis_engine::domain::regex::JavaRegex;

pub(super) const NAME: &str = "<allow-listed>";

fn regex(source: &str) -> JavaRegex {
    JavaRegex::new(source).unwrap_or_else(|error| panic!("invalid built-in pattern: {error}"))
}

static COLLECTION: LazyLock<JavaRegex> = LazyLock::new(|| {
    regex(
        r"^(?:Set|List|Collection|SortedSet|NavigableSet|EnumSet|HashSet|LinkedHashSet|TreeSet|ArrayList|ImmutableSet|ImmutableList)(?:<.*>)?$",
    )
});
static GUARD: LazyLock<JavaRegex> =
    LazyLock::new(|| regex(r"^!([A-Za-z_$][\w$]*)\.contains\(([A-Za-z_$][\w$]*)\)$"));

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

    /// The value a guard `if (!list.contains(value)) exit` checks.
    pub(super) fn guarded(
        &self,
        condition: &SyntaxNode,
        then: &SyntaxNode,
        local: &dyn Fn(&str) -> bool,
    ) -> Option<String> {
        let guard = GUARD.captures(&text(unwrap(condition)))?;
        let (collection, value) = (guard.text(1), guard.text(2));
        let usable = self.allow_lists.contains(collection)
            && !local(collection)
            && local(value)
            && exits(then);
        usable.then(|| value.to_owned())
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
