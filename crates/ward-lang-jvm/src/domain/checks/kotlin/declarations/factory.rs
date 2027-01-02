//! What the Kotlin conventions let a function be named that the usual pattern does not allow: a
//! factory named after what it gives, a composable function and a test.
use super::child;
use crate::domain::checks::kotlin::source_tokens::{children_of, is_comment, text_of, tokens};
use std::cell::OnceCell;
use std::collections::{BTreeSet, HashMap};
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

/// The classes and objects of a file by what they name among their supertypes, read once for a run
/// of a rule and only when a name asks.
#[derive(Default)]
pub(super) struct Subtypes<'a> {
    by_word: OnceCell<HashMap<&'a str, Vec<String>>>,
}

impl<'a> Subtypes<'a> {
    fn of(&self, root: &'a SyntaxNode, supertype: &str) -> BTreeSet<String> {
        let all = self.by_word.get_or_init(|| by_supertype(root));
        all.get(supertype).into_iter().flatten().cloned().collect()
    }
}

/// A factory gives the type or object of its name, or a type that the file declares as one of that
/// name. A composable function is named like a type by the convention of Compose.
pub(super) fn is_factory<'a>(subtypes: &Subtypes<'a>, root: &'a SyntaxNode, function: &SyntaxNode, name: &str) -> bool {
    let mut targets = subtypes.of(root, name);
    targets.insert(name.to_owned());
    returns_one(function, &targets) || gives_one(function, name, &targets) || is_annotated(function, &["Composable"])
}

/// For each word of the supertypes of a class or object, the names of those that write it.
fn by_supertype(root: &SyntaxNode) -> HashMap<&str, Vec<String>> {
    let mut found: HashMap<&str, Vec<String>> = HashMap::new();
    for visit in visits(root, &|kind| DECLARED_TYPES.contains(&kind)) {
        let Some(name) = child(visit.node, "simpleIdentifier").map(text) else { continue };
        let specifiers = child(visit.node, "delegationSpecifiers");
        for token in specifiers.map(tokens).unwrap_or_default() {
            found.entry(text_of(token)).or_default().push(name.clone());
        }
    }
    found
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

#[cfg(test)]
mod tests {
    use super::Subtypes;
    use ward_analysis_api::domain::ir::{Span, SyntaxNode};

    fn node(kind: &str, children: Vec<SyntaxNode>) -> SyntaxNode {
        let mut node = SyntaxNode::leaf(kind.to_owned(), Span::new(1, 1, 1, 1, 0, 1).expect("span"));
        node.children = children.into();
        node
    }

    fn token(text: &str) -> SyntaxNode {
        let mut token = node("Identifier", Vec::new());
        token.fields.insert("text", text.to_owned());
        token
    }

    fn class(name: &str, supertype: &str) -> SyntaxNode {
        let name = node("simpleIdentifier", vec![token(name)]);
        node("classDeclaration", vec![name, node("delegationSpecifiers", vec![token(supertype)])])
    }

    #[test]
    fn the_classes_of_a_file_are_walked_once_for_the_names_that_ask() {
        let root = node("kotlinFile", vec![class("A", "Base"), class("B", "Other"), class("C", "Base")]);
        let empty = node("kotlinFile", Vec::new());
        let subtypes = Subtypes::default();
        assert_eq!(subtypes.of(&root, "Base").into_iter().collect::<Vec<_>>(), ["A", "C"]);
        // what was read stands: no second walk
        assert_eq!(subtypes.of(&empty, "Other").into_iter().collect::<Vec<_>>(), ["B"]);
        assert!(subtypes.of(&root, "A").is_empty());
    }
}
