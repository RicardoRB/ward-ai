//! The types of the typed parameters and locals of one C# body, by name, so a flow site knows the
//! type of its receiver: a parameter `Process p`, a local `var c = new SqlCommand(...)`, the variable of a
//! `catch (Exception e)` or of a `foreach (Entry e in list)`.

use crate::domain::syntax::{OTHER_BODIES, child, children, name_text, sole_descendant, text};
use std::collections::{HashMap, HashSet};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The kinds of the declarations that give a name to a variable inside a body.
const VARIABLES: &[&str] = &[
    "parameter",
    "explicit_anonymous_function_parameter",
    "implicit_anonymous_function_parameter",
    "local_variable_declarator",
    "single_variable_designation",
    "declaration_expression",
    "deconstruction_element",
    "foreach_statement",
    "exception_specifier",
    "from_clause",
    "let_clause",
    "join_clause",
    "join_into_clause",
    "query_continuation",
];

/// The simple types of the fields, properties and primary-constructor parameters that the type
/// `declaration` writes, by name.
#[must_use]
pub fn member_types(declaration: &SyntaxNode) -> HashMap<String, String> {
    let mut types = HashMap::new();
    let primary = child(declaration, "primary_parameters").and_then(|list| child(list, "parameter_list"));
    for parameter in primary.into_iter().flat_map(|list| children(list, "parameter")) {
        written(parameter, &name_text(parameter), &mut types);
    }
    let members = child(declaration, "class_body").into_iter().flat_map(|body| children(body, "member_declaration"));
    for member in members.filter_map(|declared| child(declared, "member_body")?.children.first()) {
        match member.kind.as_str() {
            "field_declaration" => {
                let lists = member.children.iter().filter(|list| list.kind.ends_with("_declarators"));
                for declarator in lists.flat_map(|list| &list.children).filter(|d| child(d, "identifier").is_some()) {
                    written(member, &name_text(declarator), &mut types);
                }
            }
            "property_declaration" => {
                if let Some(name) = child(member, "member_name") {
                    written(member, &text(name), &mut types);
                }
            }
            _ => {}
        }
    }
    types
}

/// The names of the methods that the type `declaration` declares.
#[must_use]
pub fn method_names(declaration: &SyntaxNode) -> HashSet<String> {
    let members = child(declaration, "class_body").into_iter().flat_map(|body| children(body, "member_declaration"));
    members
        .filter_map(|declared| child(declared, "member_body")?.children.first())
        .filter(|member| member.kind == "method_declaration")
        .filter_map(|method| child(method, "member_name").map(name_text))
        .collect()
}

/// The simple names of the types that a type declaration derives from.
#[must_use]
pub fn base_names(declaration: &SyntaxNode) -> Vec<String> {
    child(declaration, "class_base")
        .into_iter()
        .flat_map(|list| children(list, "base_type"))
        .filter_map(|base| {
            let written = text(base);
            // A record base can pass arguments, `Base(x)`.
            simple(written.split('(').next().unwrap_or(""))
        })
        .collect()
}

/// Records the type that `node` writes for `name`, when it is a type name.
fn written(node: &SyntaxNode, name: &str, types: &mut HashMap<String, String>) {
    if let Some(found) = child(node, "type_").and_then(|t| simple(&text(t))) {
        types.insert(name.to_owned(), found);
    }
}

/// The simple types of the parameters in `parameters`, of the locals of `body` and of the
/// `members` of the enclosing type that neither of them hides, also as `this.name`.
#[must_use]
pub fn local_types(parameters: Option<&SyntaxNode>, body: &SyntaxNode, members: &HashMap<String, String>) -> HashMap<String, String> {
    let mut types = members.clone();
    for node in parameters.into_iter().chain([body]) {
        hide(node, &mut types);
    }
    types.extend(members.iter().map(|(name, found)| (format!("this.{name}"), found.clone())));
    for parameter in parameters.into_iter().flat_map(|list| children(list, "parameter")) {
        if let Some(found) = child(parameter, "type_").and_then(|t| simple(&text(t))) {
            types.insert(name_text(parameter), found);
        }
    }
    declarations(body, &mut types);
    types
}

/// The names that a parameter or a declaration of the body gives to a variable.
#[must_use]
pub fn variable_names(parameters: Option<&SyntaxNode>, body: &SyntaxNode) -> HashSet<String> {
    let mut found = HashSet::new();
    for node in parameters.into_iter().chain([body]) {
        collect_variables(node, &mut found);
    }
    found
}

fn collect_variables(node: &SyntaxNode, found: &mut HashSet<String>) {
    if VARIABLES.contains(&node.kind.as_str()) {
        found.insert(name_text(node));
    }
    node.children.iter().for_each(|c| collect_variables(c, found));
}

/// A written predefined type, such as `string` or `int`, without `?`.
fn predefined(written: &str) -> Option<String> {
    let plain = written.trim_end_matches('?');
    (is_plain(plain) && plain != "var" && plain.starts_with(|c: char| c.is_ascii_lowercase())).then(|| plain.to_owned())
}

/// The predefined types of the parameters and locals of a body, which an extension method can name.
#[must_use]
pub fn predefined_types(parameters: Option<&SyntaxNode>, body: &SyntaxNode) -> HashMap<String, String> {
    let mut types = HashMap::new();
    for parameter in parameters.into_iter().flat_map(|list| children(list, "parameter")) {
        if let Some(found) = child(parameter, "type_").and_then(|t| predefined(&text(t))) {
            types.insert(name_text(parameter), found);
        }
    }
    predefined_locals(body, &mut types);
    types
}

fn predefined_locals(node: &SyntaxNode, types: &mut HashMap<String, String>) {
    if OTHER_BODIES.contains(&node.kind.as_str()) {
        return;
    }
    if matches!(node.kind.as_str(), "local_variable_declaration" | "non_ref_local_variable_declaration")
        && let Some(found) = child(node, "local_variable_type").and_then(|t| predefined(&text(t)))
    {
        for declarator in children(node, "local_variable_declarator") {
            types.insert(name_text(declarator), found.clone());
        }
    }
    node.children.iter().for_each(|c| predefined_locals(c, types));
}

/// The `var` locals of a body with their initializers, which do not create the value they hold.
pub fn inferred_locals<'n>(node: &'n SyntaxNode, found: &mut Vec<(String, &'n SyntaxNode)>) {
    if OTHER_BODIES.contains(&node.kind.as_str()) {
        return;
    }
    if matches!(node.kind.as_str(), "local_variable_declaration" | "non_ref_local_variable_declaration")
        && child(node, "local_variable_type").is_some_and(|t| text(t) == "var")
    {
        for declarator in children(node, "local_variable_declarator").filter(|d| created(d).is_none()) {
            found.extend(child(declarator, "local_variable_initializer").map(|value| (name_text(declarator), value)));
        }
    }
    node.children.iter().for_each(|c| inferred_locals(c, found));
}

/// Removes the names that a declaration under `node` hides.
fn hide(node: &SyntaxNode, types: &mut HashMap<String, String>) {
    if VARIABLES.contains(&node.kind.as_str()) {
        types.remove(&name_text(node));
    }
    for c in &node.children {
        hide(c, types);
    }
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
