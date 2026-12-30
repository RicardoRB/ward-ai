//! Declarations the compiler would write anyway, as `SwiftUnneededOverrideCheck` and
//! `SwiftUnneededSynthesizedInitializerCheck` find them (with `SwiftMemberwiseShape`).
use super::trees::{child, compact, descendants, has_token, leaves, token};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// `swift-unneeded-override`: an override without attributes whose body only calls the super
/// method with its own parameters, in order and without defaults.
#[must_use]
pub fn unneeded_override(root: &SyntaxNode) -> Vec<Span> {
    descendants(root, "function_declaration").into_iter().filter(|function| is_unneeded(function)).map(|function| function.span).collect()
}

fn is_unneeded(function: &SyntaxNode) -> bool {
    let head = child(function, "function_head");
    let overriding = head.is_some_and(|head| has_token(head, "override"));
    let attributes = child(function, "attributes").is_some() || head.and_then(|head| child(head, "attributes")).is_some();
    if !overriding || attributes {
        return false;
    }
    let expected = child(function, "function_name").map(compact).and_then(|name| super_call(function, &name));
    expected.is_some_and(|expected| only_calls_super(function, &expected))
}

fn super_call(function: &SyntaxNode, name: &str) -> Option<String> {
    let clause = child(function, "function_signature").and_then(|signature| child(signature, "parameter_clause"));
    let mut arguments = Vec::new();
    for parameter in clause.map(|clause| descendants(clause, "parameter")).unwrap_or_default() {
        if has_token(parameter, "=") {
            return None;
        }
        arguments.push(forwarded_argument(parameter));
    }
    Some(format!("super.{name}({})", arguments.join(",")))
}

/// `label:name`, `name:name` for a single name, or `name` for an `_` label.
fn forwarded_argument(parameter: &SyntaxNode) -> String {
    let tokens: Vec<&str> = leaves(parameter).into_iter().map(|leaf| token(leaf).unwrap_or("")).take_while(|text| *text != ":").collect();
    let first = tokens.first().copied().unwrap_or("");
    if tokens.len() == 1 {
        return format!("{first}:{first}");
    }
    let label = if first == "_" { String::new() } else { format!("{first}:") };
    format!("{label}{}", tokens.get(1).copied().unwrap_or(""))
}

fn only_calls_super(function: &SyntaxNode, expected: &str) -> bool {
    let block = child(function, "function_body").and_then(|body| child(body, "code_block"));
    let mut statements = Vec::new();
    if let Some(block) = block {
        collect_statements(block, &mut statements);
    }
    let [statement] = statements[..] else {
        return false;
    };
    let call = compact(statement);
    call == expected || without_leading_keywords(&call) == expected
}

fn without_leading_keywords(statement: &str) -> &str {
    let mut text = statement;
    while let Some(rest) = ["return", "try", "await"].iter().find_map(|keyword| text.strip_prefix(keyword)) {
        text = rest;
    }
    text
}

fn collect_statements<'a>(node: &'a SyntaxNode, out: &mut Vec<&'a SyntaxNode>) {
    for child in &node.children {
        match child.kind.as_str() {
            "statement" => out.push(child),
            "statements" | "statements_impl" => collect_statements(child, out),
            _ => {}
        }
    }
}

/// `swift-unneeded-synthesized-initializer`: the only initializer of a struct, a plain
/// non-throwing `init` that takes every stored property without a default, by name and type and
/// in order, and assigns each to itself.
#[must_use]
pub fn unneeded_synthesized_initializer(root: &SyntaxNode) -> Vec<Span> {
    descendants(root, "struct_declaration")
        .into_iter()
        .filter(|struct_| !has_restricted_property(struct_))
        .filter_map(|struct_| explicit_initializer(struct_).filter(|init| is_synthesized(init, &stored_properties(struct_))))
        .map(|init| init.span)
        .collect()
}

fn members(struct_: &SyntaxNode) -> Vec<&SyntaxNode> {
    child(struct_, "struct_body").map(|body| body.children.iter().filter(|c| c.kind == "struct_member").collect()).unwrap_or_default()
}

fn member_declarations(struct_: &SyntaxNode) -> impl Iterator<Item = &SyntaxNode> {
    members(struct_).into_iter().flat_map(|member| member.children.iter()).filter(|c| c.kind == "declaration")
}

fn explicit_initializer(struct_: &SyntaxNode) -> Option<&SyntaxNode> {
    let initializers: Vec<(&SyntaxNode, &SyntaxNode)> =
        member_declarations(struct_).filter_map(|declaration| child(declaration, "initializer_declaration").map(|init| (declaration, init))).collect();
    match initializers[..] {
        // an access modifier or attribute beside the initializer makes it differ from the synthesized one
        [(declaration, init)] if declaration.children.iter().all(|c| c.kind == "initializer_declaration") => Some(init),
        _ => None,
    }
}

/// A private or file-private stored property lowers the access of the synthesized initializer.
fn has_restricted_property(struct_: &SyntaxNode) -> bool {
    member_declarations(struct_)
        .flat_map(|declaration| declaration.children.iter())
        .filter(|binding| matches!(binding.kind.as_str(), "variable_declaration" | "constant_declaration"))
        .any(|binding| has_token(binding, "private") || has_token(binding, "fileprivate"))
}

fn stored_properties(struct_: &SyntaxNode) -> Vec<(String, String)> {
    member_declarations(struct_)
        .flat_map(|declaration| declaration.children.iter())
        .filter(|binding| matches!(binding.kind.as_str(), "variable_declaration" | "constant_declaration"))
        .filter(|binding| !binding.children.iter().any(|c| c.kind == "code_block") && !has_token(binding, "="))
        .map(|binding| (descendants(binding, "declaration_identifier").first().map(|name| compact(name)).unwrap_or_default(), type_of(binding)))
        .collect()
}

fn type_of(node: &SyntaxNode) -> String {
    descendants(node, "type_annotation").first().and_then(|annotation| child(annotation, "type_")).map(compact).unwrap_or_default()
}

/// Whether a parameter has a wrapper, a result builder or `@autoclosure`, which the memberwise
/// initializer of a plain property would not give it.
fn changes_the_argument(parameter: &SyntaxNode) -> bool {
    child(parameter, "attributes").is_some()
        || descendants(parameter, "attribute").into_iter().any(|attribute| compact(attribute) == "@autoclosure")
}

fn is_synthesized(init: &SyntaxNode, properties: &[(String, String)]) -> bool {
    let plain = child(init, "initializer_head").map(compact).unwrap_or_default() == "init" && !has_token(init, "throws");
    let parameters = child(init, "parameter_clause").map(|clause| descendants(clause, "parameter")).unwrap_or_default();
    if !plain || properties.is_empty() || parameters.len() != properties.len() {
        return false;
    }
    let same = properties.iter().zip(&parameters).all(|((name, type_), parameter)| {
        child(parameter, "local_parameter_name").map(compact).unwrap_or_default() == *name
            && type_of(parameter) == *type_
            && child(parameter, "external_parameter_name").is_none()
            && child(parameter, "default_argument_clause").is_none()
            && !changes_the_argument(parameter)
    });
    let expected: Vec<String> = properties.iter().map(|(name, _)| format!("self.{name}={name}")).collect();
    let mut actual = Vec::new();
    if let Some(block) = child(init, "initializer_body").and_then(|body| child(body, "code_block")) {
        collect_statements(block, &mut actual);
    }
    same && actual.into_iter().map(compact).collect::<Vec<_>>() == expected
}

#[cfg(test)]
mod tests {
    use super::without_leading_keywords;

    #[test]
    fn leading_keywords_come_off_in_any_order() {
        assert_eq!(without_leading_keywords("returntryawaitsuper.f()"), "super.f()");
        assert_eq!(without_leading_keywords("super.f()"), "super.f()");
    }
}
