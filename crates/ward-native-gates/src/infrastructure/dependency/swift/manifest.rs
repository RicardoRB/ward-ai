//! The package locations a `Package.swift` or an Xcode project declares.

use super::locations::normalize;
use ward_analysis_engine::domain::regex::StdBuiltin;
use std::collections::BTreeSet;
use std::sync::LazyLock;

static PACKAGE_CALL: LazyLock<StdBuiltin> = LazyLock::new(|| StdBuiltin::new(r"\.package\s*\("));
static URL_ARGUMENT: LazyLock<StdBuiltin> = LazyLock::new(|| StdBuiltin::new(r#"\.package\s*\(\s*(?:name:\s*"[^"]*"\s*,\s*)?url:\s*"([^"]+)""#));
static PATH_ARGUMENT: LazyLock<StdBuiltin> = LazyLock::new(|| StdBuiltin::new(r#"\.package\s*\(\s*(?:name:\s*"[^"]*"\s*,\s*)?path:\s*"[^"]+""#));
static REPOSITORY_URL: LazyLock<StdBuiltin> = LazyLock::new(|| StdBuiltin::new(r#"repositoryURL\s*=\s*"([^"]+)""#));

/// The remote packages of a `Package.swift`; a `.package` call whose location is not a string
/// literal cannot be matched to a pin and is an error.
pub fn package_swift(source: &str) -> Result<BTreeSet<String>, String> {
    let code = without_comments(source);
    let locations: BTreeSet<String> = URL_ARGUMENT.captures_iter(&code).map(|found| normalize(&found[1])).collect();
    let urls = URL_ARGUMENT.count(&code);
    let literals = urls + PATH_ARGUMENT.count(&code);
    if PACKAGE_CALL.count(&code) == literals {
        Ok(locations)
    } else {
        Err("a .package dependency has an argument that is not a string literal, so it cannot be matched to a pin".to_owned())
    }
}

fn without_comments(source: &str) -> String {
    let mut code = String::with_capacity(source.len());
    let mut index = 0;
    while index < source.len() {
        let rest = &source[index..];
        if rest.starts_with('"') {
            let end = end_of_string(source, index);
            code.push_str(&source[index..end]);
            index = end;
        } else if rest.starts_with("//") {
            index += rest.find('\n').unwrap_or(rest.len());
        } else if let Some(comment) = rest.strip_prefix("/*") {
            index += comment.find("*/").map_or(rest.len(), |end| end + "/*".len() + "*/".len());
        } else {
            let character = rest.chars().next().unwrap_or('\0');
            code.push(character);
            index += character.len_utf8();
        }
    }
    code
}

fn end_of_string(source: &str, start: usize) -> usize {
    let bytes = source.as_bytes();
    let mut index = start + 1;
    while index < bytes.len() && bytes[index] != b'"' {
        index += if bytes[index] == b'\\' { 2 } else { 1 };
    }
    let end = (index + 1).min(bytes.len());
    (end..=bytes.len()).find(|at| source.is_char_boundary(*at)).unwrap_or(bytes.len())
}

pub fn pbxproj(source: &str) -> BTreeSet<String> {
    REPOSITORY_URL.captures_iter(source).map(|found| normalize(&found[1])).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_patterns_compile() {
        assert!(PACKAGE_CALL.compiled() && URL_ARGUMENT.compiled() && PATH_ARGUMENT.compiled() && REPOSITORY_URL.compiled());
    }

    #[test]
    fn remote_packages_are_read_and_local_ones_and_comments_are_not_locations() {
        let source = "// .package(url: \"https://x/commented\")\n/* .package(url: \"https://x/block\") */\n.package(url: \"https://github.com/a/b.git\", from: \"1\"),\n.package(name: \"n\", url: \"https://github.com/a/b\", .exact(\"1\")),\n.package(path: \"../L\"), let s = \"//not a comment\"";
        assert_eq!(package_swift(source).unwrap().into_iter().collect::<Vec<_>>(), ["github.com/a/b"]);
    }

    #[test]
    fn a_location_that_is_not_a_literal_is_an_error() {
        assert!(package_swift(".package(url: base + \"x\", from: \"1\")").unwrap_err().starts_with("a .package dependency has an argument"));
        assert!(package_swift("/* open .package(path: \"x\")").unwrap().is_empty());
        assert!(package_swift("let s = \"é\\\"q\" // é").unwrap().is_empty());
        assert!(package_swift("let s = \"open").unwrap().is_empty());
    }

    #[test]
    fn the_repositories_of_a_pbxproj_are_read() {
        assert_eq!(pbxproj("repositoryURL = \"https://github.com/vapor/vapor.git\";\nrepositoryURL=\"git@github.com:a/b.git\"").into_iter().collect::<Vec<_>>(), ["github.com/a/b", "github.com/vapor/vapor"]);
    }

    #[test]
    fn a_block_comment_inside_a_dependency_call_is_dropped_whole() {
        let source = ".package(url: \"https://github.com/a/b\"/* the pin */, from: \"1\")";
        assert_eq!(package_swift(source).unwrap().into_iter().collect::<Vec<_>>(), ["github.com/a/b"]);
        assert_eq!(without_comments("a/*b*/c/**/d"), "acd");
    }
}
