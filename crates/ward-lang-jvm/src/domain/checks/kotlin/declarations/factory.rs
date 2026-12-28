//! What the Kotlin conventions let a function be named that the usual pattern does not allow: a
//! factory named after what it gives, a composable function and a test.
use super::child;
use crate::domain::checks::kotlin::support::{children_of, is_comment, text_of, tokens};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const TYPE: &str = "type";
const DECLARED_TYPES: [&str; 2] = ["classDeclaration", "objectDeclaration"];
/// The annotations of JUnit, `kotlin.test` and TestNG that make a function a test.
const TEST_ANNOTATIONS: [&str; 5] = ["Test", "ParameterizedTest", "RepeatedTest", "TestFactory", "TestTemplate"];
/// What may stand before the object an expression body gives: `= Name`, `= Outer.Name` and an
/// annotated `= @Ann(..) Name`.
const BEFORE_AN_OBJECT: [&str; 3] = ["=", ".", ")"];

/// Whether an annotation before `fun` is one of `names`, written in full or not.
fn is_annotated(function: &SyntaxNode, names: &[&str]) -> bool {
    function
        .children
        .iter()
        .take_while(|part| text(part) != "fun")
        .flat_map(|part| visits(part, &|kind| kind == "annotation" || kind == "singleAnnotation"))
        .any(|visit| {
            let written = text(visit.node);
            let name = written.trim_start_matches('@').split('(').next().unwrap_or_default();
            names.contains(&name.rsplit(['.', ':']).next().unwrap_or_default())
        })
}

/// Whether the function is a test, whose name may hold underscores.
pub(super) fn is_test(function: &SyntaxNode) -> bool {
    is_annotated(function, &TEST_ANNOTATIONS)
}

/// A factory gives the type or object of its name, or a type that the file declares as one of that
/// name. A composable function is named like a type by the convention of Compose.
pub(super) fn is_factory(root: &SyntaxNode, function: &SyntaxNode, name: &str) -> bool {
    let mut targets = subtypes(root, name);
    targets.insert(name.to_owned());
    returns_one(function, &targets) || gives_one(function, name, &targets) || is_annotated(function, &["Composable"])
}

/// The classes and objects of the file that name `supertype` among their supertypes.
fn subtypes(root: &SyntaxNode, supertype: &str) -> BTreeSet<String> {
    visits(root, &|kind| DECLARED_TYPES.contains(&kind))
        .into_iter()
        .filter(|visit| {
            let specifiers = child(visit.node, "delegationSpecifiers");
            specifiers.is_some_and(|list| tokens(list).iter().any(|token| text_of(token) == supertype))
        })
        .filter_map(|visit| child(visit.node, "simpleIdentifier").map(text))
        .collect()
}

/// Whether the declared result type, without arguments or nullability, is a target.
fn returns_one(function: &SyntaxNode, targets: &BTreeSet<String>) -> bool {
    let parts = &function.children;
    (1..parts.len())
        .find(|&i| parts[i].kind == TYPE && text(&parts[i - 1]) == ":")
        .is_some_and(|i| {
            let declared = text(&parts[i]);
            let end = declared
                .find(|c: char| c == '<' || c == '?' || c.is_whitespace())
                .unwrap_or(declared.len());
            targets.contains(&declared[..end])
        })
}

/// Whether the expression body is a target object, or calls the constructor of a target or one
/// whose name holds the function's (`Reader` and `ReaderOfLines(`).
fn gives_one(function: &SyntaxNode, name: &str, targets: &BTreeSet<String>) -> bool {
    children_of(function, "functionBody").iter().any(|body| {
        let words: Vec<&str> = tokens(body).into_iter().filter(|t| !is_comment(t)).map(text_of).collect();
        let words: Vec<&str> = words.into_iter().filter(|word| !word.trim().is_empty()).collect();
        words.first() == Some(&"=") && (ends_in_object(&words, targets) || calls_one(&words, name, targets))
    })
}

fn ends_in_object(words: &[&str], targets: &BTreeSet<String>) -> bool {
    match words {
        [.., before, last] => BEFORE_AN_OBJECT.contains(before) && targets.contains(*last),
        _ => false,
    }
}

fn calls_one(words: &[&str], name: &str, targets: &BTreeSet<String>) -> bool {
    words.iter().enumerate().any(|(at, word)| {
        (word.contains(name) || targets.contains(*word)) && starts_a_call(&words[at + 1..])
    })
}

/// Whether `rest` starts the arguments of a call: a parenthesis or a trailing lambda, after type
/// arguments if it has them.
fn starts_a_call(rest: &[&str]) -> bool {
    let mut depth = 0_i32;
    for word in rest {
        let opened = word.matches('<').count() as i32;
        let closed = word.matches('>').count() as i32;
        if depth == 0 && opened == 0 {
            return *word == "(" || *word == "{";
        }
        depth += opened - closed;
    }
    false
}
