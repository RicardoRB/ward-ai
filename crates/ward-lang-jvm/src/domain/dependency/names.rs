//! Dotted JVM names and the tokens they are read from.
use std::collections::HashSet;
use ward_analysis_api::domain::ir::{Reference, Symbol, SyntaxNode};

/// `name` inside `owner`, or `name` alone when there is no owner.
pub(super) fn qualify(owner: &str, name: &str) -> String {
    if owner.is_empty() { name.to_owned() } else { format!("{owner}.{name}") }
}

/// The last segment of a dotted name.
pub(super) fn simple_name(qualified: &str) -> &str {
    qualified.rsplit('.').next().unwrap_or(qualified)
}

/// The part of a reference specifier after its `kind:` prefix.
pub(super) fn value_of(specifier: &str) -> &str {
    specifier.split_once(':').map_or(specifier, |(_, value)| value)
}

/// The text of every token under `node`, comments left out.
pub(super) fn dotted(node: &SyntaxNode) -> String {
    let mut text = String::new();
    append(node, &mut text);
    text
}

fn append(node: &SyntaxNode, text: &mut String) {
    if node.kind == "comment" {
        return;
    }
    if node.children.is_empty() {
        text.push_str(text_of(node));
        return;
    }
    node.children.iter().for_each(|child| append(child, text));
}

/// The text of a token, empty for a rule node.
pub(super) fn text_of(node: &SyntaxNode) -> &str {
    node.fields.get("text").map_or("", String::as_str)
}

/// The children of `node` of `kind`.
pub(super) fn children<'a>(node: &'a SyntaxNode, kind: &'a str) -> impl Iterator<Item = &'a SyntaxNode> {
    node.children.iter().filter(move |child| child.kind == kind)
}

/// The `simpleIdentifier`s of `node`, joined with dots.
pub(super) fn segments(node: &SyntaxNode) -> String {
    children(node, "simpleIdentifier").map(dotted).collect::<Vec<_>>().join(".")
}

/// Adds, for each `name:` reference, the candidates for an external class the engine can check:
/// `fqn:a.b.C` for a dotted name, and `wild:pkg=C` for a capitalised simple name under each
/// on-demand import. A first segment that is a local name, a type of the file or a single import
/// is no candidate; the resolver drops the candidates that name a project type.
// shortcut: a local name is any name the file declares as a variable, field or parameter, wherever
// it is in scope, and a pattern binding is not read; narrow it when a report shows a miss.
pub(super) fn add_external_candidates(references: &mut Vec<Reference>, locals: &HashSet<String>, declared: &[Symbol]) {
    let single: HashSet<&str> = references.iter().filter(|r| r.specifier.starts_with("import:")).map(|r| simple_name(value_of(&r.specifier))).collect();
    let aliases: HashSet<&str> = references.iter().filter(|r| r.specifier.starts_with("alias:")).filter_map(|r| value_of(&r.specifier).split_once('=')).map(|(alias, _)| alias).collect();
    let wild: Vec<&str> = references.iter().filter(|r| r.specifier.starts_with("on-demand:")).map(|r| value_of(&r.specifier)).collect();
    let own = |first: &str| locals.contains(first) || single.contains(first) || aliases.contains(first) || declared.iter().any(|symbol| simple_name(&symbol.name) == first);
    let mut added = Vec::new();
    for reference in references.iter().filter(|r| r.specifier.starts_with("name:")) {
        let value = value_of(&reference.specifier);
        let first = value.split('.').next().unwrap_or(value);
        if own(first) {
            continue;
        }
        let candidate = |specifier: String| Reference { specifier, span: reference.span, deferred: false };
        if value.contains('.') {
            added.push(candidate(format!("fqn:{value}")));
        }
        if first.chars().next().is_some_and(char::is_uppercase) {
            added.extend(wild.iter().map(|package| candidate(format!("wild:{package}={value}"))));
        }
    }
    references.extend(added);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_join_and_split_at_dots() {
        assert_eq!(qualify("", "A"), "A");
        assert_eq!(qualify("p", "A"), "p.A");
        assert_eq!(simple_name("p.q.A"), "A");
        assert_eq!(value_of("import:p.A"), "p.A");
        assert_eq!(value_of("plain"), "plain");
    }

    fn reference(specifier: &str) -> Reference {
        let span = ward_analysis_api::domain::ir::Span::new(1, 1, 1, 2, 0, 1).expect("span");
        Reference { specifier: specifier.to_owned(), span, deferred: false }
    }

    fn specifiers(references: &[Reference]) -> Vec<&str> {
        references.iter().map(|r| r.specifier.as_str()).collect()
    }

    #[test]
    fn a_dotted_name_adds_a_fully_qualified_candidate() {
        let mut references = vec![reference("name:a.b.C")];
        add_external_candidates(&mut references, &HashSet::new(), &[]);
        assert_eq!(specifiers(&references), ["name:a.b.C", "fqn:a.b.C"]);
    }

    #[test]
    fn a_capitalised_name_adds_a_wildcard_candidate_for_each_on_demand_import() {
        let mut references = vec![reference("on-demand:pkg"), reference("name:Name")];
        add_external_candidates(&mut references, &HashSet::new(), &[]);
        assert_eq!(specifiers(&references), ["on-demand:pkg", "name:Name", "wild:pkg=Name"]);
    }

    #[test]
    fn a_lowercase_simple_name_adds_nothing() {
        let mut references = vec![reference("on-demand:pkg"), reference("name:value")];
        add_external_candidates(&mut references, &HashSet::new(), &[]);
        assert_eq!(references.len(), 2);
    }

    #[test]
    fn a_local_or_single_imported_first_segment_adds_nothing() {
        let locals = HashSet::from(["a".to_owned()]);
        let mut references = vec![reference("import:x.Imported"), reference("on-demand:pkg"), reference("name:a.b.C"), reference("name:Imported.Inner")];
        add_external_candidates(&mut references, &locals, &[]);
        assert_eq!(references.len(), 4);
    }
}
