//! The names a file declares without a declaration the walk can see: those of a `/* global */`
//! comment, those of a Flow `declare` statement, and the globals of the test frameworks in a test
//! file.

use std::collections::BTreeSet;

const JEST: [&str; 16] = [
    "afterAll",
    "afterEach",
    "beforeAll",
    "beforeEach",
    "describe",
    "expect",
    "fdescribe",
    "fit",
    "it",
    "jest",
    "pit",
    "require",
    "test",
    "xdescribe",
    "xit",
    "xtest",
];

const MOCHA: [&str; 20] = [
    "after",
    "afterEach",
    "before",
    "beforeEach",
    "context",
    "describe",
    "it",
    "mocha",
    "run",
    "setup",
    "specify",
    "suite",
    "suiteSetup",
    "suiteTeardown",
    "teardown",
    "test",
    "xcontext",
    "xdescribe",
    "xit",
    "xspecify",
];

const VITEST: [&str; 18] = [
    "afterAll",
    "afterEach",
    "assert",
    "assertType",
    "bench",
    "beforeAll",
    "beforeEach",
    "chai",
    "describe",
    "expect",
    "expectTypeOf",
    "it",
    "onTestFailed",
    "onTestFinished",
    "suite",
    "test",
    "vi",
    "vitest",
];

const TEST_EXTENSIONS: [&str; 8] = ["js", "jsx", "mjs", "cjs", "ts", "tsx", "mts", "cts"];

/// The globals of Jest, Mocha and Vitest when `path` is a test file, else none.
#[must_use]
pub fn test_globals(path: &str) -> BTreeSet<String> {
    if !is_test_file(path) && !in_test_folder(path) {
        return BTreeSet::new();
    }
    JEST.iter()
        .chain(MOCHA.iter())
        .chain(VITEST.iter())
        .map(|name| (*name).to_owned())
        .collect()
}

fn is_test_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let Some((stem, extension)) = name.rsplit_once('.') else {
        return false;
    };
    TEST_EXTENSIONS.contains(&extension) && (stem.ends_with(".test") || stem.ends_with(".spec"))
}

fn in_test_folder(path: &str) -> bool {
    path.starts_with("__tests__/")
        || path.contains("/__tests__/")
        || path.starts_with("test/")
        || path.starts_with("tests/")
}

/// The names every `/* global a, b:writable, c:off -- description */` comment of `text` declares.
#[must_use]
pub fn comment_globals(text: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut from = 0;
    while let Some(found) = text[from..].find("/*") {
        let start = from + found + 2;
        from = match global_body(&text[start..]) {
            None => start,
            Some(body) => {
                let Some(end) = text[start + body..].find("*/") else {
                    break;
                };
                declare_list(&text[start + body..start + body + end], &mut names);
                start + body + end + 2
            }
        };
    }
    names
}

/// Where the list of a comment that starts `rest` begins, when the comment is a global one.
fn global_body(rest: &str) -> Option<usize> {
    let trimmed = rest.trim_start_matches(is_java_space);
    let mut at = rest.len() - trimmed.len();
    let after = trimmed.strip_prefix("global")?;
    at += "global".len();
    let after = match after.strip_prefix('s') {
        Some(plural) if plural.starts_with(is_java_space) => {
            at += 1;
            plural
        }
        _ => after,
    };
    after.starts_with(is_java_space).then_some(at + 1)
}

const fn is_java_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r')
}

fn declare_list(body: &str, names: &mut BTreeSet<String>) {
    let list = body.find("--").map_or(body, |at| &body[..at]);
    for item in list.split(',') {
        let (name, setting) = item.split_once(':').unwrap_or((item, ""));
        let name = name.trim();
        if setting.trim() != "off" && is_identifier(name) {
            names.insert(name.to_owned());
        }
    }
}

fn is_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_' || c == '$')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
}

/// The kinds of a Flow `declare` statement that name a value.
const DECLARED_VALUES: [&str; 5] = ["var", "let", "const", "function", "class"];

/// The names the Flow `declare var|let|const|function|class name` statements of `text` declare,
/// `declare export` and `declare export default` included: the type stripper blanks the statements,
/// so the tree does not show them. A statement counts when `declare` starts its line.
#[must_use]
pub fn flow_declarations(text: &str) -> BTreeSet<String> {
    text.lines().filter_map(|line| declared_name(line.trim_start())).collect()
}

fn declared_name(line: &str) -> Option<String> {
    let mut words = line
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '$'))
        .filter(|word| !word.is_empty());
    if words.next()? != "declare" {
        return None;
    }
    let mut kind = words.next()?;
    if kind == "export" {
        kind = words.next()?;
        if kind == "default" {
            kind = words.next()?;
        }
    }
    let name = words.next()?;
    (DECLARED_VALUES.contains(&kind) && is_identifier(name)).then(|| name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_global_comment_declares_its_names_but_not_those_turned_off() {
        let names = comment_globals("/* globals a, b:writable, c: off -- d */ x /*global e*/");
        assert_eq!(
            names.into_iter().collect::<Vec<_>>(),
            ["a", "b", "e"].map(str::to_owned)
        );
        assert!(comment_globals("/* globalist a */").is_empty());
    }

    #[test]
    fn a_flow_declare_statement_declares_its_value_name() {
        let text = "declare function helper(x: number): number;\n  declare var __FLAG__: boolean;\n\
                    declare class Foo { m(): void }\ndeclare export function later(): void;\n\
                    declare module.exports: { r: number };\ndeclare type T = number;\n\
                    const declared = declare(x);\n";
        assert_eq!(
            flow_declarations(text).into_iter().collect::<Vec<_>>(),
            ["Foo", "__FLAG__", "helper", "later"].map(str::to_owned)
        );
    }

    #[test]
    fn a_test_file_sees_the_test_framework_globals() {
        assert!(test_globals("src/a.test.ts").contains("describe"));
        assert!(test_globals("src/__tests__/a.js").contains("vi"));
        assert!(test_globals("tests/a.js").contains("it"));
        assert!(test_globals("src/a.ts").is_empty());
    }
}
