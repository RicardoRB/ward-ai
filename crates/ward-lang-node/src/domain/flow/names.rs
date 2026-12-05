//! The names the lowering gives to functions, as `NodeFunctionNames`, and to modules, as
//! `NodeModuleNames`.

use super::syntax::first_identifier;
use crate::domain::syntax::{first_of, parts, text};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::regex::JavaRegex;

static EXTENSION: LazyLock<JavaRegex> =
    LazyLock::new(|| JavaRegex::new("\\.(?:[cm]?[jt]s|[jt]sx)$").expect("the extension pattern"));
static INDEX: LazyLock<JavaRegex> =
    LazyLock::new(|| JavaRegex::new("(?:^|/)index$").expect("the index pattern"));

/// The own name of a function, else the name of the variable or member that holds it.
pub(super) fn function_name(function: &SyntaxNode, hint: Option<&str>) -> String {
    for part in parts(function) {
        if matches!(
            part.kind.as_str(),
            "identifier" | "classElementName" | "propertyName"
        ) {
            return text(part);
        }
    }
    if let Some(hint) = hint {
        return hint.to_owned();
    }
    let span = function.span;
    format!("<anonymous>@{}:{}", span.start_line(), span.start_column())
}

/// The owner and name of a member of the object that a variable holds.
pub(super) fn member_name(property: &SyntaxNode, owner: Option<&str>) -> Option<String> {
    let name = first_of(&parts(property), "propertyName")?;
    owner.map(|owner| format!("{owner}#{}", text(name)))
}

/// The name of a declared variable.
pub(super) fn variable_name(variable: &SyntaxNode) -> Option<String> {
    first_identifier(variable).map(text)
}

/// The module name of the file at `path`: the path without its script extension and `index`.
pub(super) fn module_of(path: &str) -> String {
    let slashed = path.replace('\\', "/");
    let bare = replace_first(&EXTENSION, &slashed);
    replace_first(&INDEX, &bare)
}

fn replace_first(pattern: &JavaRegex, text: &str) -> String {
    let Some(&(start, end)) = pattern.find_all(text).first() else {
        return text.to_owned();
    };
    let chars: Vec<char> = text.chars().collect();
    chars[..start].iter().chain(&chars[end..]).collect()
}

/// The folder of the file at `path`, empty at the root.
pub(super) fn directory_of(path: &str) -> String {
    let slashed = path.replace('\\', "/");
    slashed
        .rfind('/')
        .map_or_else(String::new, |cut| slashed[..cut].to_owned())
}

/// The module that `specifier` names in a file of `directory`.
pub(super) fn resolve(directory: &str, specifier: &str) -> String {
    if !specifier.starts_with("./") && !specifier.starts_with("../") {
        return specifier.to_owned();
    }
    let mut found: Vec<&str> = Vec::new();
    let joined = format!("{directory}/{specifier}");
    for part in joined.split('/') {
        if part == ".." {
            if found.pop().is_none() {
                return specifier.to_owned();
            }
        } else if !part.is_empty() && part != "." {
            found.push(part);
        }
    }
    module_of(&found.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_module_drops_its_extension_and_index() {
        assert_eq!(module_of("src/lib/index.ts"), "src/lib");
        assert_eq!(module_of("a.mjs"), "a");
        assert_eq!(resolve("src/app", "../lib/util.js"), "src/lib/util");
        assert_eq!(resolve("", "../x"), "../x");
        assert_eq!(resolve("src", "lodash"), "lodash");
        assert_eq!(directory_of("a.ts"), "");
    }
}
