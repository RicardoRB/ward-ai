//! The types of the typed parameters and locals of one C# body, by name, so a flow site knows the
//! type of its receiver: a parameter `Process p`, a local `var c = new SqlCommand(...)`, the variable of a
//! `catch (Exception e)` or of a `foreach (Entry e in list)`.

use crate::domain::syntax::{OTHER_BODIES, child, children, name_text, sole_descendant, text};
use std::collections::HashMap;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The simple types of the parameters in `parameters` and of the locals of `body`.
#[must_use]
pub fn local_types(parameters: Option<&SyntaxNode>, body: &SyntaxNode) -> HashMap<String, String> {
    let mut types = HashMap::new();
    for parameter in parameters.into_iter().flat_map(|list| children(list, "parameter")) {
        if let Some(found) = child(parameter, "type_").and_then(|t| simple(&text(t))) {
            types.insert(name_text(parameter), found);
        }
    }
    declarations(body, &mut types);
    types
}

fn declarations(node: &SyntaxNode, types: &mut HashMap<String, String>) {
    if OTHER_BODIES.contains(&node.kind.as_str()) {
        return;
    }
    if matches!(
        node.kind.as_str(),
        "local_variable_declaration" | "non_ref_local_variable_declaration"
    ) {
        let declared = child(node, "local_variable_type").map(text).unwrap_or_default();
        for declarator in children(node, "local_variable_declarator") {
            let found = if declared == "var" { created(declarator) } else { simple(&declared) };
            if let Some(found) = found {
                types.insert(name_text(declarator), found);
            }
        }
    }
    if matches!(node.kind.as_str(), "exception_specifier" | "foreach_statement")
        && let Some(found) = child(node, "type_").or_else(|| child(node, "local_variable_type")).and_then(|t| simple(&text(t)))
        && child(node, "identifier").is_some()
    {
        types.insert(name_text(node), found);
    }
    for c in &node.children {
        declarations(c, types);
    }
}

/// The type of an initializer that is one creation, `new T(...)`, and nothing else.
fn created(declarator: &SyntaxNode) -> Option<String> {
    let initializer = child(declarator, "local_variable_initializer")?;
    let creation = sole_descendant(initializer, "object_creation_expression")?;
    simple(&text(child(creation, "type_")?))
}

/// The simple name of a written type, or none when it is not a type name: the last segment of
/// a dotted name that starts with an upper-case letter, without type arguments or `?`.
#[must_use]
pub fn simple(written: &str) -> Option<String> {
    let mut plain = written.to_owned();
    if let Some(open) = plain.find('<')
        && let Some(close) = plain.rfind('>').filter(|&close| close > open)
    {
        plain.replace_range(open..=close, "");
    }
    plain.retain(|c| c != '?');
    let segments: Vec<&str> = plain.split('.').collect();
    let last = *segments.last()?;
    let all_plain = segments.iter().all(|s| is_plain(s));
    (all_plain && last.starts_with(|c: char| c.is_ascii_uppercase())).then(|| last.to_owned())
}

/// Whether `text` is one identifier of ASCII letters, digits and underscores.
#[must_use]
pub fn is_plain(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

#[cfg(test)]
mod tests {
    use super::simple;

    #[test]
    fn a_simple_type_is_the_last_upper_case_segment_without_arguments() {
        assert_eq!(simple("System.Data.SqlCommand").as_deref(), Some("SqlCommand"));
        assert_eq!(simple("List<int>?").as_deref(), Some("List"));
        assert_eq!(simple("int"), None);
        assert_eq!(simple("a..B"), None);
        assert_eq!(simple(""), None);
    }
}
