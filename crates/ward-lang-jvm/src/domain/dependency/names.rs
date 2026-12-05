//! Dotted JVM names and the tokens they are read from.
use ward_analysis_api::domain::ir::SyntaxNode;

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
}
