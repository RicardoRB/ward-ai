//! The targets a `Package.swift` declares literally, as `PackageManifestTargets` reads them.
//!
//! shortcut: a computed manifest is unreadable and falls back to the implicit module, upgrade with
//! `swift package dump-package`.
use regex::Regex;
use std::sync::LazyLock;
use super::SwiftTarget;

static TARGET_CALL: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"\.(target|executableTarget|testTarget|macro)\(").ok());
static NAME: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r#"name:\s*"([^"]+)""#).ok());
static PATH: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r#"path:\s*"([^"]+)""#).ok());
static DEPENDENCIES: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"dependencies:\s*\[([^\]]*)\]").ok());
static PRODUCT: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"\.product\([^)]*\)").ok());
static STRING: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r#""([^"]+)""#).ok());
static COMPUTED: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"\bfor\s+[A-Za-z0-9_]+\s+in\b|\+=|\.map\b|\.append\(|\.filter\b").ok());
static LIBRARY: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"\.library\(").ok());
static TARGETS: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"targets:\s*\[([^\]]*)\]").ok());
static LINE_COMMENT: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"//[^\n]*").ok());

/// The targets of `manifest`, or none when the manifest computes them.
pub(super) fn read(manifest: &str) -> Option<Vec<SwiftTarget>> {
    let (Some(comment), Some(computed), Some(call)) = (LINE_COMMENT.as_ref(), COMPUTED.as_ref(), TARGET_CALL.as_ref()) else {
        return None;
    };
    let text = comment.replace_all(manifest, "");
    if computed.is_match(&text) || !literal_target_list(&text) {
        return None;
    }
    let mut targets = Vec::new();
    let mut from = 0;
    while let Some(found) = call.captures_at(&text, from) {
        let (Some(whole), Some(kind)) = (found.get(0), found.get(1)) else {
            break;
        };
        let arguments = arguments_from(&text, whole.end());
        targets.push(target_of(kind.as_str(), arguments)?);
        // a target named inside another target's dependencies is not a declaration of its own
        from = whole.end() + arguments.len();
    }
    Some(targets)
}

/// The targets that the library products of `manifest` list, or `*` alone when a product does not
/// write them literally.
pub(super) fn library_targets(manifest: &str) -> Vec<String> {
    let (Some(comment), Some(library), Some(strings)) = (LINE_COMMENT.as_ref(), LIBRARY.as_ref(), STRING.as_ref()) else {
        return Vec::new();
    };
    let text = comment.replace_all(manifest, "");
    let mut targets = Vec::new();
    for found in library.find_iter(&text) {
        let arguments = arguments_from(&text, found.end());
        let Some(list) = first(TARGETS.as_ref(), arguments) else {
            return vec!["*".to_owned()];
        };
        targets.extend(strings.captures_iter(&list).filter_map(|c| c.get(1)).map(|m| m.as_str().to_owned()));
    }
    targets
}

fn literal_target_list(text: &str) -> bool {
    text.find("targets:").is_none_or(|declared| text[declared + "targets:".len()..].trim_start().starts_with('['))
}

fn first(pattern: Option<&Regex>, text: &str) -> Option<String> {
    pattern?.captures(text)?.get(1).map(|m| m.as_str().to_owned())
}

fn target_of(kind: &str, arguments: &str) -> Option<SwiftTarget> {
    let name = first(NAME.as_ref(), arguments)?;
    let directory = first(PATH.as_ref(), arguments).map_or_else(|| default_directory(kind, &name), |path| normalized(&path));
    Some(SwiftTarget { name, directories: vec![directory], files: Vec::new(), dependencies: dependencies_of(arguments) })
}

fn default_directory(kind: &str, name: &str) -> String {
    format!("{}{name}", if kind == "testTarget" { "Tests/" } else { "Sources/" })
}

fn dependencies_of(arguments: &str) -> Vec<String> {
    let (Some(product), Some(strings)) = (PRODUCT.as_ref(), STRING.as_ref()) else {
        return Vec::new();
    };
    let without = product.replace_all(arguments, "");
    first(DEPENDENCIES.as_ref(), &without)
        .map(|list| strings.captures_iter(&list).filter_map(|c| c.get(1)).map(|m| m.as_str().to_owned()).collect())
        .unwrap_or_default()
}

/// The text from `start` to the parenthesis that closes the call, included.
fn arguments_from(text: &str, start: usize) -> &str {
    let mut depth = 1;
    let mut end = start;
    for (offset, character) in text[start..].char_indices() {
        if depth == 0 {
            break;
        }
        match character {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        end = start + offset + character.len_utf8();
    }
    &text[start..end]
}

fn normalized(path: &str) -> String {
    let trimmed = path.strip_prefix("./").unwrap_or(path);
    trimmed.strip_suffix('/').unwrap_or(trimmed).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literal_targets_give_their_directories_and_dependencies_and_a_computed_manifest_gives_none() {
        let manifest = r#"
            let package = Package(name: "Shop", targets: [
                .target(name: "Core", dependencies: [.product(name: "X", package: "x")]),
                .executableTarget(name: "App", dependencies: ["Core", .target(name: "Other")], path: "./Apps/App/"),
                // .target(name: "Commented")
                .testTarget(name: "CoreTests", dependencies: ["Core"]),
            ])
        "#;
        let targets = read(manifest).expect("literal");
        let shapes: Vec<(&str, &str, Vec<String>)> =
            targets.iter().map(|t| (t.name.as_str(), t.directories[0].as_str(), t.dependencies.clone())).collect();
        assert_eq!(
            shapes,
            [
                ("Core", "Sources/Core", vec![]),
                ("App", "Apps/App", vec!["Core".to_owned(), "Other".to_owned()]),
                ("CoreTests", "Tests/CoreTests", vec!["Core".to_owned()]),
            ]
        );
        assert!(read("let names = [\"A\"]\nlet package = Package(targets: names.map { .target(name: $0) })").is_none());
        assert!(read("let package = Package(targets: all)").is_none());
        let products = r#"products: [.library(name: "Kit", type: .dynamic, targets: ["Core", "UI"]), .executable(name: "t", targets: ["T"])]"#;
        assert_eq!(library_targets(products), ["Core", "UI"]);
        assert_eq!(library_targets(r#".library(name: "Kit", targets: names)"#), ["*"]);
    }
}
