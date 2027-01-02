//! `path-params`: the parameters of a path template are defined, valid and used.
use super::{OpenApiFinding, findings};
use crate::domain::document::{DocNode, Kind, OpenApiDocument, View};
use std::collections::HashMap;
use super::Row;

/// The rules of this module, by name.
pub(super) const RULES: &[Row] = &[
    ("path-params", path_params),
];

const METHODS: [&str; 8] = ["get", "head", "post", "put", "patch", "delete", "options", "trace"];
const DECORATION: [char; 5] = ['{', '}', '?', '*', ';'];

/// The parameters of a path item or an operation by name, in the order they were first defined.
#[derive(Default)]
struct Defined<'a>(Vec<(String, &'a DocNode)>);

impl<'a> Defined<'a> {
    fn contains(&self, name: &str) -> bool {
        self.0.iter().any(|(known, _)| known == name)
    }

    fn put(&mut self, name: String, node: &'a DocNode) {
        match self.0.iter_mut().find(|(known, _)| *known == name) {
            Some(slot) => slot.1 = node,
            None => self.0.push((name, node)),
        }
    }
}

/// A path, the parameter names its template expects and the path item's own parameters.
struct Template<'a> {
    path: &'a str,
    expected: Vec<String>,
    top: Defined<'a>,
}

/// Checks every path and every operation of the document.
pub(super) fn path_params(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    let mut found = Vec::new();
    let mut unique: HashMap<String, &str> = HashMap::new();
    for path in document.parts().paths() {
        let item = document.resolve(&path.value);
        if item.kind != Kind::Object {
            continue;
        }
        let normalized = replace_templates(&path.key);
        if let Some(first) = unique.insert(normalized, &path.key) {
            found.push(findings::at(
                item,
                format!("Paths \"{first}\" and \"{}\" must not be equivalent.", path.key),
            ));
        }
        inspect(document, &path.key, item, &mut found);
    }
    found
}

/// The byte ranges of the template parameters `{;?name*}` of a path, left to right.
fn templates(path: &str) -> Vec<(usize, usize)> {
    let bytes = path.as_bytes();
    let mut ranges = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        match template_end(bytes, index) {
            Some(end) => {
                ranges.push((index, end));
                index = end;
            }
            None => index += 1,
        }
    }
    ranges
}

/// The end of the template that starts at `start`, if one does:
/// `\{;?\??[a-zA-Z0-9_-]+\*?\}`.
fn template_end(bytes: &[u8], start: usize) -> Option<usize> {
    if bytes[start] != b'{' {
        return None;
    }
    let mut index = start + 1;
    for optional in *b";?" {
        if bytes.get(index) == Some(&optional) {
            index += 1;
        }
    }
    let name = bytes[index.min(bytes.len())..]
        .iter()
        .take_while(|byte| byte.is_ascii_alphanumeric() || **byte == b'_' || **byte == b'-')
        .count();
    if name == 0 {
        return None;
    }
    index += name;
    if bytes.get(index) == Some(&b'*') {
        index += 1;
    }
    (bytes.get(index) == Some(&b'}')).then_some(index + 1)
}

fn replace_templates(path: &str) -> String {
    let mut result = String::new();
    let mut last = 0;
    for (start, end) in templates(path) {
        result.push_str(&path[last..start]);
        result.push('%');
        last = end;
    }
    result.push_str(&path[last..]);
    result
}

fn inspect(
    document: &OpenApiDocument,
    path: &str,
    item: &DocNode,
    found: &mut Vec<OpenApiFinding>,
) {
    let expected = expected(path, item, found);
    let mut top = Defined::default();
    parameters(document, item, &mut top, found);
    let template = Template { path, expected, top };
    for method in &item.entries {
        let operation = document.resolve(&method.value);
        if METHODS.contains(&method.key.as_str()) && operation.kind == Kind::Object {
            check_operation(document, &template, operation, found);
        }
    }
}

fn expected(path: &str, item: &DocNode, found: &mut Vec<OpenApiFinding>) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for (start, end) in templates(path) {
        let name: String = path[start..end]
            .chars()
            .filter(|character| !DECORATION.contains(character))
            .collect();
        if names.contains(&name) {
            found.push(findings::at(
                item,
                format!("Path \"{path}\" must not use parameter \"{{{name}}}\" multiple times."),
            ));
        } else {
            names.push(name);
        }
    }
    names
}

fn check_operation(
    document: &OpenApiDocument,
    template: &Template<'_>,
    operation: &DocNode,
    found: &mut Vec<OpenApiFinding>,
) {
    let mut own = Defined::default();
    parameters(document, operation, &mut own, found);
    let mut defined = Defined(template.top.0.clone());
    for (name, node) in own.0 {
        defined.put(name, node);
    }
    for (name, node) in &defined.0 {
        if !template.expected.contains(name) {
            found.push(findings::at(
                node,
                format!("Parameter \"{name}\" must be used in path \"{}\".", template.path),
            ));
        }
    }
    for name in &template.expected {
        if !defined.contains(name) {
            found.push(findings::at(
                operation,
                format!(
                    "Operation must define parameter \"{{{name}}}\" as expected by path \"{}\".",
                    template.path
                ),
            ));
        }
    }
}

/// Records the named path parameters of `owner` and reports the invalid ones.
fn parameters<'a>(
    document: &'a OpenApiDocument,
    owner: &'a DocNode,
    seen: &mut Defined<'a>,
    found: &mut Vec<OpenApiFinding>,
) {
    let Some(list) = document
        .get(owner, "parameters", View::Resolved)
        .filter(|list| list.kind == Kind::Array)
    else {
        return;
    };
    for item in &list.items {
        let parameter = document.resolve(item);
        let Some(name) = parameter.get("name") else {
            continue;
        };
        if parameter.kind != Kind::Object || parameter.get("in").is_none_or(|place| place.text != "path") {
            continue;
        }
        if parameter.get("required").is_none_or(|required| required.text != "true") {
            found.push(findings::at(
                parameter,
                format!(
                    "Path parameter \"{}\" must have \"required\" property that is set to \"true\".",
                    name.text
                ),
            ));
        }
        if seen.contains(&name.text) {
            found.push(findings::at(
                parameter,
                format!("Path parameter \"{}\" must not be defined multiple times.", name.text),
            ));
        } else {
            seen.put(name.text.clone(), parameter);
        }
    }
}
