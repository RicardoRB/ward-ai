//! The nullness rules of the Kotlin typer, as 0.12.x `KotlinNullness` and `NullnessState` give
//! them: what a written type says, what an inferred declaration may claim, and when a use of a
//! nullable variable is smart-cast to non-null by a guard before it.
use crate::domain::types::jtype::JType;
use crate::domain::types::syntax::text;
use std::collections::HashMap;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::Nullness;

/// A guard whose text is longer is not read: it cannot be one of the short guard forms.
const MAX_GUARD_TEXT: usize = 200;
const EXITS: [&str; 4] = ["return", "throw", "break", "continue"];

/// What a written type says: `T?` may be null, and a class type is not. A type that does not
/// resolve to a class is unknown: a type variable or an alias may stand for a nullable type.
pub(super) fn written(written: Option<&SyntaxNode>, ty: Option<&JType>) -> Nullness {
    let Some(written) = written else { return Nullness::Unknown };
    if text(written).ends_with('?') {
        return Nullness::Nullable;
    }
    if ty.is_some_and(|resolved| !matches!(resolved, JType::Var(_))) { Nullness::NonNull } else { Nullness::Unknown }
}

/// The nullness of a property: its written type, or for an inferred type only a literal
/// initializer. A `var` that may be null is unknown, because another thread can change it.
pub(super) fn property(node: &SyntaxNode, written_type: Option<&SyntaxNode>, ty: Option<&JType>, literal: bool) -> Nullness {
    let declared = if written_type.is_none() && literal { Nullness::NonNull } else { written(written_type, ty) };
    let mutable = node.children.iter().any(|part| part.kind == "'var'");
    if mutable && declared == Nullness::Nullable { Nullness::Unknown } else { declared }
}

/// Whether an expression is a non-null literal with no operation applied to it.
pub(super) fn is_literal(expression: &SyntaxNode) -> bool {
    let mut current = expression;
    while current.kind != "atomicExpression" {
        if current.children.len() != 1 {
            return false;
        }
        current = &current.children[0];
    }
    current.children.len() == 1 && current.children[0].kind == "literalConstant" && text(&current.children[0]) != "null"
}

/// The nullness the typer found for the variables of a unit, and the guards of the function it is
/// typing.
#[derive(Default)]
pub(super) struct State {
    declared: HashMap<usize, Nullness>,
    guards: Option<HashMap<String, usize>>,
}

impl State {
    /// Remembers the nullness of the variable declared at `identifier`.
    pub(super) fn remember(&mut self, identifier: &SyntaxNode, value: Nullness) {
        self.declared.insert(identifier.span.start_offset(), value);
    }

    /// Starts typing the body of `function`; the guards to restore afterwards.
    pub(super) fn enter(&mut self, function: &SyntaxNode) -> Option<HashMap<String, usize>> {
        let mut guards = HashMap::new();
        collect_guards(function, &mut guards);
        self.guards.replace(guards)
    }

    pub(super) fn restore(&mut self, outer: Option<HashMap<String, usize>>) {
        self.guards = outer;
    }

    /// The nullness of a use at `identifier` of the variable declared at `declaration`. A nullable
    /// variable is unknown after a guard of its name, which smart-casts it, and outside a function.
    pub(super) fn used(&self, declaration: usize, identifier: &SyntaxNode) -> Nullness {
        let value = self.declared.get(&declaration).copied().unwrap_or(Nullness::Unknown);
        if value != Nullness::Nullable {
            return value;
        }
        let Some(guards) = &self.guards else { return Nullness::Unknown };
        match guards.get(&text(identifier)) {
            Some(guard) if *guard < identifier.span.start_offset() => Nullness::Unknown,
            _ => Nullness::Nullable,
        }
    }
}

fn collect_guards(node: &SyntaxNode, guards: &mut HashMap<String, usize>) {
    let written = text(node);
    if written.len() <= MAX_GUARD_TEXT
        && let Some(name) = guard_name(&written)
    {
        let start = node.span.start_offset();
        guards.entry(name).and_modify(|first| *first = (*first).min(start)).or_insert(start);
    }
    node.children.iter().for_each(|part| collect_guards(part, guards));
}

fn is_word(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

/// The length of the run of word characters that starts `text`.
fn word_length(text: &str) -> usize {
    text.find(|c: char| !is_word(c)).unwrap_or(text.len())
}

/// The name a guard of the forms `x != null`, `null == x`, `x is T`, `x !is T`, `x ?: return`
/// and `requireNotNull(x)` checks, read from text without spaces.
fn guard_name(text: &str) -> Option<String> {
    null_check(text).or_else(|| type_check(text)).or_else(|| elvis_exit(text)).or_else(|| require_not_null(text))
}

fn null_check(text: &str) -> Option<String> {
    let words = word_length(text);
    let rest = &text[words..];
    if words > 0 && (rest == "!=null" || rest == "==null") {
        return Some(text[..words].to_owned());
    }
    let name = text.strip_prefix("null!=").or_else(|| text.strip_prefix("null=="))?;
    (!name.is_empty() && name.chars().all(is_word)).then(|| name.to_owned())
}

/// `^(\w+)!?is[A-Z]`: the longest run of word characters before `is` or `!is` and a capital.
fn type_check(text: &str) -> Option<String> {
    let words = word_length(text);
    let capital_after = |rest: &str, prefix: &str| rest.strip_prefix(prefix).and_then(|tail| tail.chars().next()).is_some_and(|c| c.is_ascii_uppercase());
    (1..=words).rev().find(|cut| capital_after(&text[*cut..], "is") || (*cut == words && capital_after(&text[*cut..], "!is"))).map(|cut| text[..cut].to_owned())
}

fn elvis_exit(text: &str) -> Option<String> {
    let words = word_length(text);
    let rest = text[words..].strip_prefix("?:")?;
    (words > 0 && EXITS.iter().any(|exit| rest.starts_with(exit))).then(|| text[..words].to_owned())
}

fn require_not_null(text: &str) -> Option<String> {
    let inner = text.strip_prefix("requireNotNull(").or_else(|| text.strip_prefix("checkNotNull("))?;
    let words = word_length(inner);
    (words > 0 && inner[words..].starts_with(')')).then(|| inner[..words].to_owned())
}

#[cfg(test)]
mod tests {
    use super::guard_name;

    #[test]
    fn reads_the_name_of_each_guard_form_and_nothing_else() {
        assert_eq!(guard_name("a!=null").as_deref(), Some("a"));
        assert_eq!(guard_name("b==null").as_deref(), Some("b"));
        assert_eq!(guard_name("null!=c").as_deref(), Some("c"));
        assert_eq!(guard_name("null==d1").as_deref(), Some("d1"));
        assert_eq!(guard_name("eisString").as_deref(), Some("e"));
        assert_eq!(guard_name("f!isString").as_deref(), Some("f"));
        assert_eq!(guard_name("aisBisC").as_deref(), Some("aisB"));
        assert_eq!(guard_name("g?:return").as_deref(), Some("g"));
        assert_eq!(guard_name("h?:throwX()").as_deref(), Some("h"));
        assert_eq!(guard_name("requireNotNull(i)").as_deref(), Some("i"));
        assert_eq!(guard_name("checkNotNull(j)x").as_deref(), Some("j"));
        assert_eq!(guard_name("a!=nullx"), None);
        assert_eq!(guard_name("null!=a.b"), None);
        assert_eq!(guard_name("xisstring"), None);
        assert_eq!(guard_name("k?:0"), None);
        assert_eq!(guard_name("requireNotNull(a.b)"), None);
        assert_eq!(guard_name("!=null"), None);
    }
}
