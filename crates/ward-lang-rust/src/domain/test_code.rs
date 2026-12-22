//! The one definition of Rust test code that every Rust rule and the report share (#1349): the
//! attributes that make an item test code, a module named `tests`, the files that are tests by
//! their path, and the paths that are not production code (examples, benchmarks, build scripts).
use super::trees::{child, name, text};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::regex::StdBuiltin;

static TEST_ATTRIBUTE: LazyLock<StdBuiltin> = LazyLock::new(|| {
    StdBuiltin::new(r"^#!?\[(?:cfg\(test\)|(?:[A-Za-z_][A-Za-z_0-9]*::)*(?:test|rstest|test_case|bench)(?:\(.*\))?)\]$")
});
static CFG_ALL: LazyLock<StdBuiltin> =
    LazyLock::new(|| StdBuiltin::new(r"^#!?\[cfg\(\s*all\((.*)\)\s*\)\]$"));
const TESTS_DIRECTORY: &str = "tests";
const TESTS_FILE: &str = "tests.rs";
const SOURCE_DIRECTORY: &str = "src";
const NON_PRODUCTION_DIRECTORIES: [&str; 2] = ["examples", "benches"];
const BUILD_SCRIPT: &str = "build.rs";

/// Whether the written attribute, outer or inner, marks its item as test code: `#[cfg(test)]`,
/// `#![cfg(test)]`, `#[test]`, a path ending in `test` such as `#[tokio::test(flavor = "x")]`,
/// `#[rstest]`, `#[test_case(..)]`, `#[bench]`, or `#[cfg(all(.., test, ..))]`.
#[must_use]
pub fn is_test_attribute(attribute: &str) -> bool {
    TEST_ATTRIBUTE.is_match(attribute) || cfg_all_has_test(attribute)
}

/// Whether `attribute` is `#[cfg(all(..))]` with `test` as one of its terms.
fn cfg_all_has_test(attribute: &str) -> bool {
    let Some(all) = CFG_ALL.captures(attribute) else {
        return false;
    };
    top_level_terms(&all[1]).contains(&"test")
}

/// The comma-separated terms of `list` that are not inside parentheses, trimmed.
#[must_use]
pub fn top_level_terms(list: &str) -> Vec<&str> {
    let mut terms = Vec::new();
    let mut depth = 0_i32;
    let mut start = 0;
    for (index, character) in list.char_indices() {
        match character {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                terms.push(list[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    terms.push(list[start..].trim());
    terms
}

/// An item that is a module named `tests`, such as one gated by `cfg(any(test, fuzzing))`.
#[must_use]
pub fn is_tests_module(node: &SyntaxNode) -> bool {
    node.kind == "item"
        && child(node, "visItem")
            .and_then(|vis| child(vis, "module"))
            .and_then(|module| child(module, "identifier"))
            .is_some_and(|identifier| name(identifier) == "tests")
}

/// Whether `node` is test code by what it says itself: a test attribute among its outer or inner
/// attributes (the root of a file that starts with `#![cfg(test)]`, or a module that does), or
/// being a module named `tests`. The code below it is test code too; the caller carries that down.
#[must_use]
pub fn is_test_item(node: &SyntaxNode) -> bool {
    let module = child(node, "visItem").and_then(|vis| child(vis, "module"));
    is_tests_module(node) || has_test_attribute(node) || module.is_some_and(has_test_attribute)
}

fn has_test_attribute(node: &SyntaxNode) -> bool {
    let attributes = node.children.iter().filter(|c| matches!(c.kind.as_str(), "outerAttribute" | "innerAttribute"));
    attributes.into_iter().any(|a| is_test_attribute(&text(a)))
}

/// Whether the file is test code by its path: it sits under a `tests` directory or is `tests.rs`.
#[must_use]
pub fn is_test_path(path: &str) -> bool {
    let parts: Vec<&str> = path.split(['/', '\\']).collect();
    parts.contains(&TESTS_DIRECTORY) || parts.last() == Some(&TESTS_FILE)
}

/// Whether the file belongs to an integration test by its path: it sits under a `tests` directory
/// that is not part of the sources under `src`, so it is never compiled into the library.
#[must_use]
pub fn is_integration_test_path(path: &str) -> bool {
    path.split(['/', '\\']).take_while(|part| *part != SOURCE_DIRECTORY).any(|part| part == TESTS_DIRECTORY)
}

/// Whether the file holds tests or samples by its path: a test file, or a file under `examples`
/// or `benches`.
#[must_use]
pub fn is_test_or_sample_path(path: &str) -> bool {
    is_test_path(path) || path.split(['/', '\\']).any(|part| NON_PRODUCTION_DIRECTORIES.contains(&part))
}

/// Whether the file is not production code by its path: a test or sample file, or a `build.rs`.
#[must_use]
pub fn is_non_production_path(path: &str) -> bool {
    is_test_or_sample_path(path) || path.split(['/', '\\']).next_back() == Some(BUILD_SCRIPT)
}

#[cfg(test)]
mod tests {
    use super::{is_integration_test_path, is_non_production_path, is_test_attribute, is_test_path};

    #[test]
    fn cfg_test_and_test_attributes_mark_test_code_with_any_path_to_the_attribute() {
        assert!(is_test_attribute("#[cfg(test)]"));
        assert!(is_test_attribute("#[test]"));
        assert!(is_test_attribute("#[tokio::test]"));
        assert!(is_test_attribute("#[tokio::test(flavor=\"multi_thread\")]"));
        assert!(!is_test_attribute("#[inline]"));
        assert!(!is_test_attribute("#[cfg(feature=\"test\")]"));
    }

    #[test]
    fn cfg_all_with_a_test_term_is_test_code_but_not_one_that_negates_it() {
        assert!(is_test_attribute("#[cfg(all(test,feature=\"x\"))]"));
        assert!(is_test_attribute("#[cfg(all(unix,test))]"));
        assert!(!is_test_attribute("#[cfg(all(unix,not(test)))]"));
        assert!(!is_test_attribute("#[cfg(all(any(x,test,y)))]"));
        assert!(!is_test_attribute("#[cfg(not(test))]"));
    }

    #[test]
    fn tests_rs_and_files_under_a_tests_directory_are_test_paths() {
        assert!(is_test_path("src/tests.rs"));
        assert!(is_test_path("crates/a/tests/it.rs"));
        assert!(is_test_path("tests\\it.rs"));
        assert!(!is_test_path("src/lib.rs"));
        assert!(!is_test_path("src/attests.rs"));
    }

    #[test]
    fn a_tests_directory_under_src_is_no_integration_test() {
        assert!(is_integration_test_path("tests/it.rs"));
        assert!(is_integration_test_path("crates/a/tests/common/mod.rs"));
        assert!(!is_integration_test_path("src/tests/it.rs"));
        assert!(!is_integration_test_path("crates/a/src/tests.rs"));
    }

    #[test]
    fn examples_benches_and_build_scripts_are_not_production_but_not_tests() {
        for path in ["examples/a.rs", "crates/x/benches/b.rs", "build.rs", "crates/x/build.rs", "src/tests.rs"] {
            assert!(is_non_production_path(path), "{path}");
        }
        for path in ["examples/a.rs", "benches/b.rs", "build.rs"] {
            assert!(!is_test_path(path), "{path}");
        }
        assert!(!is_non_production_path("src/lib.rs"));
        assert!(!is_non_production_path("src/mybuild.rs"));
    }
}
