//! The values whose `Debug` may write line breaks as they are, so a macro that writes one with
//! `Debug` does not escape it: an error or report, whose message is often written raw, a value of
//! a type with a hand-written `Debug`, and what an unknown macro makes. Names are judged by every
//! binding of the enclosing function, without telling its scopes apart.

use super::accesses::contains;
use crate::domain::trees::{all, child, find, is_token, leaves, name, text};
use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The macros whose value holds no message that is written raw.
const PLAIN_MACROS: [&str; 7] = ["format", "format_args", "vec", "concat", "stringify", "env", "include_str"];
/// The methods whose closure takes the error.
const ERROR_METHODS: [&str; 4] = ["map_err", "unwrap_or_else", "or_else", "inspect_err"];
const RAW_SUFFIXES: [&str; 2] = ["Error", "Report"];
const BEFORE_VALUE: [&str; 6] = ["&", "&&", "*", "(", "mut", "ref"];

/// What is raw in one file, found only when it is first asked for.
pub(super) struct RawDebug<'a> {
    tree: &'a SyntaxNode,
    /// The types with a hand-written `Debug`.
    written: OnceCell<HashSet<String>>,
    /// The `impl` blocks of a raw type.
    impls: OnceCell<Vec<Span>>,
    /// The raw names of each function, by where it starts.
    names: HashMap<usize, Rc<HashSet<String>>>,
}

impl<'a> RawDebug<'a> {
    pub(super) fn of(tree: &'a SyntaxNode) -> Self {
        Self { tree, written: OnceCell::new(), impls: OnceCell::new(), names: HashMap::new() }
    }

    /// Whether the value spelled by the tokens `words`, inside `function`, may be written raw.
    pub(super) fn holds(&mut self, words: &[String], function: Option<&SyntaxNode>) -> bool {
        let Some(root) = words.iter().find(|w| is_word(w) && !BEFORE_VALUE.contains(&w.as_str())) else {
            return false;
        };
        self.made_raw(words) || function.is_some_and(|f| self.names_of(f).contains(root))
    }

    fn written(&self) -> &HashSet<String> {
        self.written.get_or_init(|| all(self.tree, "traitImpl").into_iter().filter_map(debug_of).collect())
    }

    fn raw_type(&self, segment: &str) -> bool {
        RAW_SUFFIXES.iter().any(|suffix| segment.ends_with(suffix)) || self.written().contains(segment)
    }

    /// Whether `words` start with a macro that is not plain, or with a path that names a raw
    /// type, as a constructor call and a struct literal do.
    fn made_raw(&self, words: &[String]) -> bool {
        let start = words.iter().position(|w| !BEFORE_VALUE.contains(&w.as_str())).unwrap_or(words.len());
        let mut at = start;
        let mut segments = Vec::new();
        while let Some(segment) = words.get(at).filter(|w| is_word(w)) {
            segments.push(segment.as_str());
            if words.get(at + 1).is_none_or(|w| w != "::") {
                break;
            }
            at += 2;
        }
        if words.get(at + 1).is_some_and(|w| w == "!") {
            return segments.last().is_some_and(|called| !PLAIN_MACROS.contains(called));
        }
        segments.iter().any(|segment| self.raw_type(segment))
    }

    fn names_of(&mut self, function: &SyntaxNode) -> Rc<HashSet<String>> {
        let start = function.span.start_offset();
        if let Some(known) = self.names.get(&start) {
            return Rc::clone(known);
        }
        let mut found = HashSet::new();
        self.bindings(function, &mut found);
        if self.in_raw_impl(function) {
            found.insert("self".to_owned());
        }
        let found = Rc::new(found);
        self.names.insert(start, Rc::clone(&found));
        found
    }

    fn in_raw_impl(&self, function: &SyntaxNode) -> bool {
        let impls = self.impls.get_or_init(|| {
            let blocks = ["inherentImpl", "traitImpl"].iter().flat_map(|kind| all(self.tree, kind));
            blocks.filter(|block| implemented(block).is_some_and(|of| self.raw_type(&of))).map(|block| block.span).collect()
        });
        impls.iter().any(|i| contains(*i, function.span))
    }

    fn bindings(&self, node: &SyntaxNode, found: &mut HashSet<String>) {
        match node.kind.as_str() {
            "tupleStructPattern" if is_error_pattern(node) => bound(node, found),
            "letStatement" => self.of_let(node, found),
            "functionParamPattern" | "closureParam" => self.of_typed(node, found),
            "expression" => error_closures(node, found),
            _ => {}
        }
        node.children.iter().for_each(|c| self.bindings(c, found));
    }

    /// The names that a parameter or `let` binds with a raw written type.
    fn of_typed(&self, node: &SyntaxNode, found: &mut HashSet<String>) {
        if child(node, "type_").is_some_and(|written| words(written).iter().any(|w| self.raw_type(w))) {
            node.children.iter().filter(|c| c.kind.starts_with("pattern")).for_each(|c| bound(c, found));
        }
    }

    fn of_let(&self, node: &SyntaxNode, found: &mut HashSet<String>) {
        self.of_typed(node, found);
        if child(node, "expression").is_some_and(|value| self.made_raw(&words(value)))
            && let Some(pattern) = child(node, "patternNoTopAlt")
        {
            bound(pattern, found);
        }
    }
}

/// The tokens of `node`.
pub(super) fn words(node: &SyntaxNode) -> Vec<String> {
    let mut found = Vec::new();
    leaves(node, &mut found);
    found.into_iter().map(text).collect()
}

pub(super) fn is_word(written: &str) -> bool {
    written.starts_with(|c: char| c == '_' || c.is_alphabetic())
}

/// The names that the pattern `node` binds.
fn bound(node: &SyntaxNode, found: &mut HashSet<String>) {
    if node.kind == "identifierPattern"
        && let Some(identifier) = child(node, "identifier")
    {
        found.insert(name(identifier));
    }
    node.children.iter().for_each(|c| bound(c, found));
}

fn is_error_pattern(node: &SyntaxNode) -> bool {
    node.children.first().map(text).is_some_and(|path| path == "Err" || path.ends_with("::Err"))
}

/// The parameters of the closures that a method such as `map_err` hands the error to.
fn error_closures(call: &SyntaxNode, found: &mut HashSet<String>) {
    let [_, dot, method, ..] = call.children.as_slice() else {
        return;
    };
    if !is_token(dot, "'.'") || !ERROR_METHODS.contains(&text(method).as_str()) {
        return;
    }
    let parameters = child(call, "callParams").into_iter().flat_map(|p| all(p, "closureParameters"));
    parameters.for_each(|p| bound(p, found));
}

/// The name of the type that an `impl` block is for.
fn implemented(block: &SyntaxNode) -> Option<String> {
    let segment = find(child(block, "type_")?, "typePathSegment")?;
    find(segment, "identifier").map(name)
}

/// The type of a hand-written `impl .. Debug for Type`.
fn debug_of(block: &SyntaxNode) -> Option<String> {
    let at = block.children.iter().position(|c| is_token(c, "'for'"))?;
    let written = text(block.children.get(at.checked_sub(1)?)?);
    let last = written.rsplit("::").next()?;
    (last == "Debug").then(|| implemented(block)).flatten()
}

#[cfg(test)]
mod tests {
    use super::RawDebug;
    use ward_analysis_api::domain::ir::{Span, SyntaxNode};

    fn node(kind: &'static str, (start, end): (usize, usize), children: Vec<SyntaxNode>) -> SyntaxNode {
        let span = Span::new(1, start + 1, 1, end + 1, start, end).expect("span");
        let mut node = SyntaxNode::leaf(kind, span);
        node.children = children.into();
        node
    }

    fn token(kind: &'static str, written: &str) -> SyntaxNode {
        let mut leaf = node(kind, (0, 0), vec![]);
        leaf.fields.insert("text", written.to_owned());
        leaf
    }

    fn for_type(name: &str) -> SyntaxNode {
        let identifier = node("identifier", (0, 0), vec![token("IDENTIFIER", name)]);
        node("type_", (0, 0), vec![node("typePathSegment", (0, 0), vec![identifier])])
    }

    fn inherent(of: &str, at: (usize, usize), mut body: Vec<SyntaxNode>) -> SyntaxNode {
        body.insert(0, for_type(of));
        node("inherentImpl", at, body)
    }

    fn of_trait(written: &str, of: &str, at: (usize, usize), mut body: Vec<SyntaxNode>) -> SyntaxNode {
        body.splice(0..0, [token("path", written), token("'for'", "for"), for_type(of)]);
        node("traitImpl", at, body)
    }

    fn function(at: (usize, usize), body: Vec<SyntaxNode>) -> SyntaxNode {
        node("function_", at, body)
    }

    fn file(items: Vec<SyntaxNode>) -> SyntaxNode {
        node("crate", (0, 1000), items)
    }

    /// Whether `self` is raw in each function of `tree`, in source order.
    fn raw_self(tree: &SyntaxNode) -> Vec<bool> {
        fn functions<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
            if node.kind == "function_" {
                found.push(node);
            }
            node.children.iter().for_each(|c| functions(c, found));
        }
        let mut found = Vec::new();
        functions(tree, &mut found);
        let mut raw = RawDebug::of(tree);
        found.into_iter().map(|f| raw.holds(&["self".to_owned()], Some(f))).collect()
    }

    #[test]
    fn self_is_raw_in_a_method_of_an_error_or_of_a_type_with_a_written_debug() {
        let error = file(vec![inherent("MyError", (0, 20), vec![function((5, 15), vec![])])]);
        assert_eq!(raw_self(&error), [true]);
        let written_later = file(vec![
            inherent("Raw", (0, 20), vec![function((5, 15), vec![])]),
            of_trait("fmt::Debug", "Raw", (30, 50), vec![]),
        ]);
        assert_eq!(raw_self(&written_later), [true]);
    }

    #[test]
    fn self_is_raw_in_every_impl_block_of_a_raw_type() {
        let tree = file(vec![
            inherent("MyError", (0, 20), vec![function((5, 15), vec![])]),
            of_trait("Display", "MyError", (30, 50), vec![function((35, 45), vec![])]),
            inherent("MyError", (60, 80), vec![function((65, 75), vec![])]),
        ]);
        assert_eq!(raw_self(&tree), [true, true, true]);
    }

    #[test]
    fn self_is_raw_wherever_a_raw_impl_is_around_the_function() {
        let plain_in_raw = file(vec![inherent(
            "MyError",
            (0, 100),
            vec![function((10, 90), vec![inherent("Plain", (20, 80), vec![function((30, 70), vec![])])])],
        )]);
        assert_eq!(raw_self(&plain_in_raw), [true, true]);
        let raw_in_plain = file(vec![inherent(
            "Plain",
            (0, 100),
            vec![function((10, 90), vec![of_trait("Display", "MyError", (20, 80), vec![function((30, 70), vec![])])])],
        )]);
        assert_eq!(raw_self(&raw_in_plain), [false, true]);
    }

    #[test]
    fn self_is_not_raw_outside_a_raw_impl() {
        let tree = file(vec![
            function((0, 10), vec![]),
            inherent("Plain", (20, 40), vec![function((25, 35), vec![])]),
            of_trait("Display", "Plain", (50, 70), vec![function((55, 65), vec![])]),
            inherent("MyError", (80, 90), vec![]),
        ]);
        assert_eq!(raw_self(&tree), [false, false, false]);
    }

    #[test]
    fn the_impl_blocks_are_searched_once_for_the_file_and_the_kept_answer_is_read() {
        let method = function((5, 15), vec![]);
        let free = function((30, 40), vec![]);
        let tree = file(vec![inherent("MyError", (0, 20), vec![method.clone()]), free.clone()]);
        let words = ["self".to_owned()];
        let mut raw = RawDebug::of(&tree);
        assert!(raw.impls.get().is_none());
        assert!(raw.holds(&words, Some(&method)));
        let kept = raw.impls.get().map(|impls| impls.as_ptr());
        assert!(!raw.holds(&words, Some(&free)));
        assert_eq!(raw.impls.get().map(|impls| impls.as_ptr()), kept);

        // an answer that the tree does not give shows that the question does not search it again
        let mut seeded = RawDebug::of(&tree);
        assert_eq!(seeded.impls.set(vec![free.span]), Ok(()));
        assert!(seeded.holds(&words, Some(&free)));
    }
}
