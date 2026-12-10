//! Reads the tree of an Android XML file for the checks. The `android`, `app` and `tools`
//! prefixes are taken as written, not resolved through `xmlns`: shortcut, a file that binds the
//! Android namespace to another prefix is not read; upgrade when a real project does.
use crate::domain::syntax;
use ward_analysis_api::domain::ir::SyntaxNode;

pub const ANDROID: &str = "android";

/// Every element of the tree in document order, the root first.
pub fn elements(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        if node.kind == syntax::ELEMENT {
            found.push(node);
            pending.extend(node.children.iter().rev());
        }
    }
    found
}

/// The name of an element, or an empty text for a node that is not one.
pub fn name(element: &SyntaxNode) -> &str {
    field(element, syntax::NAME)
}

fn field<'a>(node: &'a SyntaxNode, key: &str) -> &'a str {
    node.fields.get(key).map_or("", String::as_str)
}

/// The attributes of an element.
pub fn attributes(element: &SyntaxNode) -> impl Iterator<Item = &SyntaxNode> {
    element.children.iter().filter(|child| child.kind == syntax::ATTRIBUTE)
}

/// The attribute `prefix:local` of an element; `prefix` may be empty.
pub fn attribute<'a>(element: &'a SyntaxNode, prefix: &str, local: &str) -> Option<&'a SyntaxNode> {
    attributes(element).find(|child| field(child, syntax::PREFIX) == prefix && field(child, syntax::LOCAL) == local)
}

/// The value of an attribute node.
pub fn value(attribute: &SyntaxNode) -> &str {
    field(attribute, syntax::VALUE)
}

/// The prefix of an attribute node.
pub fn prefix(attribute: &SyntaxNode) -> &str {
    field(attribute, syntax::PREFIX)
}

/// The local name of an attribute node.
pub fn local(attribute: &SyntaxNode) -> &str {
    field(attribute, syntax::LOCAL)
}

/// Whether an element has the attribute `android:local` with the value `true`.
pub fn android_true(element: &SyntaxNode, local: &str) -> bool {
    attribute(element, ANDROID, local).is_some_and(|found| value(found) == "true")
}

/// Whether an element has a child element named `name`.
pub fn has_child(element: &SyntaxNode, child_name: &str) -> bool {
    element.children.iter().any(|child| child.kind == syntax::ELEMENT && name(child) == child_name)
}
