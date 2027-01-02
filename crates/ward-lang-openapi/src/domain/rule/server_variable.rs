//! `oas3-server-variables`: the variables of a server URL are defined, used and valid.
use super::{OpenApiFinding, fields, findings, url_syntax};
use crate::domain::document::{DocNode, Kind, OpenApiDocument, View};
use super::Row;

/// The rules of this module, by name.
pub(super) const RULES: &[Row] = &[
    ("oas3-server-variables", server_variables),
];

const VARIABLES: &str = "variables";
const INVALID_LIMIT: usize = 5;
const INVALID: &str = "Invalid Server Object";

/// Checks every server object: of the document, a path item and an operation.
pub(super) fn server_variables(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    let mut found = Vec::new();
    for server in document.parts().servers() {
        check(document, document.resolve(server), &mut found);
    }
    for path in document.parts().paths() {
        servers(document, document.resolve(&path.value), &mut found);
    }
    for operation in document.parts().operations() {
        servers(document, operation.node, &mut found);
    }
    found
}

fn servers(document: &OpenApiDocument, owner: &DocNode, found: &mut Vec<OpenApiFinding>) {
    for server in fields::listed(document, owner, "servers") {
        check(document, server, found);
    }
}

/// The names between braces in `url`, left to right: `\{(.+?)\}`.
fn variable_names(url: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut rest = url;
    while let Some(open) = rest.find('{') {
        rest = &rest[open + 1..];
        let after = rest;
        if let Some(first) = after.chars().next().filter(|first| *first != '\n') {
            let body = &after[first.len_utf8()..];
            if let Some(close) = body.find('}').filter(|close| !body[..*close].contains('\n')) {
                names.push(format!("{first}{}", &body[..close]));
                rest = &body[close + 1..];
            }
        }
    }
    names
}

fn check(document: &OpenApiDocument, server: &DocNode, found: &mut Vec<OpenApiFinding>) {
    let url = server.get("url").filter(|url| url.kind == Kind::String);
    let (Some(url), Kind::Object) = (url, server.kind) else {
        found.push(findings::at(server, INVALID));
        return;
    };
    let names = variable_names(&url.text);
    let variables = document
        .get(server, VARIABLES, View::Resolved)
        .filter(|node| node.kind == Kind::Object);
    let defined: Vec<&str> = variables
        .map(|node| node.entries.iter().map(|entry| entry.key.as_str()).collect())
        .unwrap_or_default();
    for entry in variables.map_or(&[][..], |node| node.entries.as_slice()) {
        if !names.contains(&entry.key) {
            found.push(findings::at(
                &entry.value,
                format!(
                    "Server's \"variables\" object has unused defined \"{}\" url variable.",
                    entry.key
                ),
            ));
        }
    }
    if names.is_empty() {
        return;
    }
    let missing: Vec<&str> = names
        .iter()
        .map(String::as_str)
        .filter(|name| !defined.contains(name))
        .collect();
    if !missing.is_empty() {
        found.push(findings::at(
            variables.unwrap_or(server),
            format!(
                "Not all server's variables are described with \"variables\" object. Missed: {}.",
                missing.join(", ")
            ),
        ));
    }
    if let Some(node) = variables {
        described(node, &names, &url.text, found);
    }
}

fn described(variables: &DocNode, names: &[String], url: &str, found: &mut Vec<OpenApiFinding>) {
    let mut pairs: Vec<(&str, Vec<String>)> = Vec::new();
    for entry in &variables.entries {
        if !names.contains(&entry.key) || entry.value.kind != Kind::Object {
            continue;
        }
        let fallback = entry.value.get("default");
        if let Some(values) = entry.value.get("enum") {
            if let Some(default) = fallback
                && !values.items.iter().any(|item| item.text == default.text)
            {
                found.push(findings::at(
                    default,
                    format!("Server Variable \"{}\" has a default not listed in the enum.", entry.key),
                ));
            }
            pairs.push((&entry.key, values.items.iter().map(|item| item.text.clone()).collect()));
        } else {
            pairs.push((&entry.key, fallback.map(|node| vec![node.text.clone()]).unwrap_or_default()));
        }
        if fallback.is_none() {
            found.push(findings::at(
                &entry.value,
                format!("Server Variable \"{}\" has a missing default.", entry.key),
            ));
        }
    }
    substitutions(variables, url, &pairs, found);
}

fn substitutions(
    variables: &DocNode,
    url: &str,
    pairs: &[(&str, Vec<String>)],
    found: &mut Vec<OpenApiFinding>,
) {
    if pairs.is_empty() || pairs.iter().any(|(_, values)| values.is_empty()) {
        return;
    }
    let mut invalid = Vec::new();
    expand(url, pairs, &mut invalid);
    if invalid.len() >= INVALID_LIMIT {
        found.push(findings::at(
            variables,
            format!(
                "At least 5 substitutions of server variables resulted in invalid URLs: {} and more",
                invalid[..INVALID_LIMIT].join(", ")
            ),
        ));
    } else if !invalid.is_empty() {
        found.push(findings::at(
            variables,
            format!(
                "A few substitutions of server variables resulted in invalid URLs: {}",
                invalid.join(", ")
            ),
        ));
    }
}

/// Substitutes every combination of values, stopping once enough invalid URLs are known.
fn expand(url: &str, pairs: &[(&str, Vec<String>)], invalid: &mut Vec<String>) {
    let Some(((name, values), rest)) = pairs.split_first() else {
        if !url_syntax::valid(url) {
            invalid.push(url.to_owned());
        }
        return;
    };
    for value in values {
        if invalid.len() >= INVALID_LIMIT {
            return;
        }
        expand(&url.replace(&format!("{{{name}}}"), &value.replace(' ', "%20")), rest, invalid);
    }
}
