//! What the facts of one file read of the other files of the project, as a key (#1273).
//!
//! The facts of a file (an import nothing uses, an item nothing uses, a `Copy` receiver) depend on
//! two things in other files, and only on those:
//!
//! 1. the declarations: every item with its signature, visibility, attributes, `use`, `mod` and
//!    macro definitions, the manifests, the paths of the files and the toolchain's sources. That is
//!    the text of each file with the bodies of its functions left out, those of an `impl` or a
//!    `trait` included, hashed once for the project ([`Surfaces::global`]); a body edit leaves it
//!    as it was.
//! 2. the uses: whether and how another file writes a name that this file declares or imports.
//!    That is, for each such name, the files that spell it ([`Surfaces::of`]), each with the ways
//!    its left-out bodies write it ([`written`](super::written)): the paths, the calls and whether
//!    they are awaited, the bindings and local `use`s that decide what it means there. The file itself is among them,
//!    which changes nothing, since an edit of its own text changes its key anyway. A spelling is any
//!    identifier token, in a body or in a macro, or a capture of a format string, so it includes
//!    every use the analyzer could find.
//!
//! A file's key is the declarations digest with its own uses, so an edit that adds, removes or
//! redirects a use of an item of this file in another file changes this file's key and no other.
//!
//! Some of what is written in a function body is still seen by the other files, so its text is part
//! of the declarations:
//!
//! - an `impl` block (a trait is implemented for the whole crate wherever the block is written),
//!   with its header and items but not the bodies of its methods, a `macro_rules!` definition
//!   (`#[macro_export]` publishes it at the crate root from any depth) and a macro 2.0 definition:
//!   the innermost of a left-out body, an `impl` and a macro definition decides;
//! - the whole body of a function whose type or value comes out of it: a `const fn` (an array type
//!   of another file evaluates it) or a method of a `const impl`, and a function returning
//!   `impl Trait` (or a macro in the return type), `async` or not: the analyzer reads the hidden
//!   type for the size, the `Drop` and the auto traits (`Send`, `Sync`) of another file's values;
//! - every body, in a project with a type alias or an associated type of `impl Trait`, whose hidden
//!   type comes out of the bodies of any function that defines it.
//!
//! The body of an `async fn` or a `gen fn` with a written type stays out, though its value is a
//! hidden type too. The facts read its size, its drop glue and its auto traits, and the analyzer
//! takes all three from what the coroutine captures, which is every parameter whatever the body
//! does, and from a list of what is held across `await`, which it leaves empty
//! (`coroutine_hidden_types` of `ra_ap_hir_ty`). An analyzer that fills that list makes the body
//! readable: `an_async_body_edit_that_no_other_file_reads` of `partial_check` then fails.
//!
//! One kind of body reaches other files through what it leaves unsaid. A body too heavy for the type
//! inference is blanked before the analyzer is asked ([`large`](super::large)), and what it uses then
//! counts by name instead of by resolution, so the facts of a file that owns a name spelled there
//! change when the body crosses the limit. Which bodies are over it is decided before any key is made
//! ([`decision`](super::decision)), and a name that such a body mentions is marked in the keys
//! ([`Surfaces::marks`]). An edit of a body within the limit changes no key for it. A body that can be
//! that heavy ([`Surfaces::heavy`]) and has an `include!`, whose names follow the decision, joins the
//! key of every file.
use super::attribute_names;
use super::expansion;
use super::usage::captured_names;
use super::weight;
use super::written::Written;
use ra_ap_syntax::{AstNode, Edition, NodeOrToken, SourceFile, SyntaxKind, SyntaxNode, SyntaxToken, WalkEvent, ast};
use std::collections::{BTreeMap, BTreeSet};

/// A digest of the files, by position, whose left-out bodies mention each name.
pub(super) type Marks = BTreeMap<String, u64>;

/// How many ancestors up from the function name the `impl` that owns the method sits.
const IMPL_ANCESTOR_DEPTH: usize = 3;

/// One file read: its declarations hash, the names it declares or imports and every name it spells.
pub(super) struct Read {
    declarations: u64,
    /// The hash of the whole text, for a project that declares an opaque alias.
    whole: u64,
    /// Whether the file holds a type alias or an associated type of `impl Trait`.
    opaque_alias: bool,
    own: BTreeSet<String>,
    spelled: BTreeSet<String>,
    /// The digest of the ways the left-out bodies write each name.
    written: BTreeMap<String, u64>,
    /// What the file says about the weight of the bodies of the project.
    texts: weight::Texts,
    /// The digest of what in the file decides the expansion of a macro call.
    expansion: u64,
    /// Whether the file has an `include!`.
    includes: bool,
}

/// The keys of every file of a project.
pub(super) struct Surfaces {
    global: String,
    /// A digest of everything that decides what a macro call in a body expands to.
    macros: String,
    paths: Vec<String>,
    own: Vec<BTreeSet<String>>,
    /// A digest of the files, by position in `paths`, that spell each name.
    spelling: BTreeMap<String, u64>,
    /// The positions in `paths` of the files that spell each name, to look a name up in them only.
    spellers: BTreeMap<String, Vec<u32>>,
    /// The bodies that can be too heavy for the type inference, by path.
    heavy: BTreeMap<String, weight::Heavy>,
}

impl Surfaces {
    /// The surfaces of the files `reads` (by path), `others` (the manifests) and `toolchain`, which
    /// names the sources the standard library is read from.
    pub(super) fn new(mut reads: Vec<(String, Read)>, others: &BTreeMap<String, String>, toolchain: &str) -> Self {
        reads.sort_unstable_by(|left, right| left.0.cmp(&right.0));
        let mut hash = Fnv::default();
        hash.feed(toolchain);
        others.iter().for_each(|(path, text)| {
            hash.feed(path);
            hash.feed(text);
        });
        let macros = macros_digest(&hash, &reads);
        let mut spelling: BTreeMap<String, Fnv> = BTreeMap::new();
        let mut spellers: BTreeMap<String, Vec<u32>> = BTreeMap::new();
        let opaque_alias = reads.iter().any(|(_, read)| read.opaque_alias);
        let heavy = weight::heavy(reads.iter().map(|(path, read)| (path.as_str(), &read.texts, &read.spelled)));
        for (index, (path, read)) in reads.iter().enumerate() {
            hash.feed(path);
            hash.number(if opaque_alias { read.whole } else { read.declarations });
            if let Some(bodies) = heavy.get(path).filter(|bodies| bodies.include != 0) {
                hash.number(bodies.include);
            }
            for name in &read.spelled {
                let digest = spelling.entry(name.clone()).or_default();
                digest.number(index as u64);
                digest.number(read.written.get(name).copied().unwrap_or_default());
                spellers.entry(name.clone()).or_default().push(index as u32);
            }
        }
        let spelling = spelling.into_iter().map(|(name, files)| (name, files.value)).collect();
        let (paths, reads): (Vec<String>, Vec<Read>) = reads.into_iter().unzip();
        Self { global: hash.finish(), macros, paths, own: reads.into_iter().map(|read| read.own).collect(), spelling, spellers, heavy }
    }

    /// What every file reads of the declarations of the project: a digest of all of them, the
    /// manifests and the toolchain.
    pub(super) fn global(&self) -> &str {
        &self.global
    }

    /// What decides the expansion of a macro call in any body: see [`expansion`](super::expansion).
    /// Once a file of the project has an `include!`, which reads the text of another, it covers the
    /// whole text of every file.
    pub(super) fn macros(&self) -> &str {
        &self.macros
    }

    /// The paths of the files that spell `name` as an identifier anywhere, in a body or a macro.
    pub(super) fn spelling(&self, name: &str) -> impl Iterator<Item = &str> {
        self.spellers.get(name).into_iter().flatten().map(|index| self.paths[*index as usize].as_str())
    }

    /// The bodies that can be too heavy for the type inference, by the path of their file.
    pub(super) fn heavy(&self) -> &BTreeMap<String, weight::Heavy> {
        &self.heavy
    }

    /// What the decision that the bodies of `over`, by path and where they start, are left out adds
    /// to the keys.
    pub(super) fn marks(&self, over: &BTreeMap<String, Vec<u32>>) -> Marks {
        if over.is_empty() {
            return Marks::default();
        }
        let marked = |name: &str, index: u32| {
            let path = &self.paths[index as usize];
            let (Some(starts), Some(bodies)) = (over.get(path), self.heavy.get(path)) else { return false };
            starts.iter().any(|&start| bodies.mentions(start, name))
        };
        let marks = self.spellers.iter().filter_map(|(name, files)| {
            let mut digest = Fnv::default();
            let mut any = false;
            for &index in files.iter().filter(|&&index| marked(name, index)) {
                digest.number(u64::from(index));
                any = true;
            }
            any.then(|| (name.clone(), digest.value))
        });
        marks.collect()
    }

    /// The key of the facts of the file at `path` in a run that decided `marks`; empty for a path the
    /// project does not hold.
    pub(super) fn of(&self, path: &str, marks: &Marks) -> String {
        let Ok(index) = self.paths.binary_search_by(|candidate| candidate.as_str().cmp(path)) else { return String::new() };
        let mut hash = Fnv::default();
        hash.feed(&self.global);
        for name in &self.own[index] {
            hash.feed(name);
            hash.number(self.spelling.get(name).copied().unwrap_or_default());
            hash.number(marks.get(name).copied().unwrap_or_default());
        }
        hash.finish()
    }
}

/// The digest of what expands a macro: `toolchain_and_manifests`, then each file of `reads`.
fn macros_digest(toolchain_and_manifests: &Fnv, reads: &[(String, Read)]) -> String {
    let mut hash = Fnv { value: toolchain_and_manifests.value };
    let includes = reads.iter().any(|(_, read)| read.includes);
    for (path, read) in reads {
        hash.feed(path);
        hash.number(read.expansion);
        if includes {
            hash.number(read.whole);
        }
    }
    hash.finish()
}

impl Read {
    /// The text a read is kept as between runs: a read depends on the text of its file alone.
    pub(super) fn encode(&self) -> String {
        let (declarations, whole) = (self.declarations.to_string(), self.whole.to_string());
        let mut value = serde_json::json!({ "d": declarations, "w": whole, "a": self.opaque_alias, "o": self.own, "s": self.spelled, "m": self.written, "e": self.expansion.to_string(), "i": self.includes });
        // Most files write no body that calls a macro and define none.
        if self.texts != weight::Texts::default() {
            value["b"] = self.texts.encode();
        }
        value.to_string()
    }

    /// The read `text` holds, or none when it is not the text of [`Read::encode`].
    pub(super) fn decode(text: &str) -> Option<Self> {
        let value: serde_json::Value = serde_json::from_str(text).ok()?;
        let names = |key: &str| -> Option<BTreeSet<String>> { value.get(key)?.as_array()?.iter().map(|name| name.as_str().map(str::to_owned)).collect() };
        let digest = |key: &str| -> Option<u64> { value.get(key)?.as_str()?.parse().ok() };
        let (declarations, whole, opaque_alias) = (digest("d")?, digest("w")?, value.get("a")?.as_bool()?);
        let written = value.get("m")?.as_object()?.iter().map(|(name, ways)| ways.as_u64().map(|ways| (name.clone(), ways))).collect::<Option<_>>()?;
        let texts = match value.get("b") {
            Some(kept) => weight::Texts::decode(kept)?,
            None => weight::Texts::default(),
        };
        let (expansion, includes) = (digest("e")?, value.get("i")?.as_bool()?);
        Some(Self { declarations, whole, opaque_alias, own: names("o")?, spelled: names("s")?, written, texts, expansion, includes })
    }
}

/// Reads one file.
pub(super) fn read(text: &str) -> Read {
    let parsed = SourceFile::parse(text, Edition::CURRENT);
    let tree = parsed.tree();
    let mut walk = Walk::default();
    for event in tree.syntax().preorder_with_tokens() {
        match event {
            WalkEvent::Enter(NodeOrToken::Node(node)) => walk.enter(&node),
            WalkEvent::Leave(NodeOrToken::Node(node)) => walk.leave(&node),
            WalkEvent::Enter(NodeOrToken::Token(token)) => walk.token(&token),
            WalkEvent::Leave(NodeOrToken::Token(_)) => {}
        }
    }
    let mut read = walk.finish();
    // A file of an older edition may name something `gen`, which the current one does not parse, and
    // a body would be lost or cut: its bodies are read as that edition reads them.
    if !parsed.errors().is_empty() {
        read.texts = weight::Reader::of(SourceFile::parse(text, Edition::Edition2021).tree().syntax(), &read.spelled);
    }
    read
}

/// The state of the walk of one file.
#[derive(Default)]
struct Walk {
    declarations: Fnv,
    whole: Fnv,
    opaque_alias: bool,
    spelled: BTreeSet<String>,
    written: Written,
    own: BTreeSet<String>,
    weights: weight::Reader,
    expansion: expansion::Walk,
    /// For each body left out, `impl` and macro definition around the walk, whether it is kept.
    around: Vec<bool>,
}

impl Walk {
    fn left_out(&self) -> bool {
        self.around.last() == Some(&false)
    }

    fn enter(&mut self, node: &SyntaxNode) {
        if let Some(kept) = decides(node) {
            self.around.push(kept);
        }
        self.opaque_alias |= is_opaque_alias(node);
        declared_name(node, &mut self.own);
        spell_attribute_names(node, &mut self.spelled);
        self.written.enter(node);
        self.weights.enter(node);
        self.expansion.enter(node);
    }

    fn leave(&mut self, node: &SyntaxNode) {
        self.written.leave(node);
        self.weights.leave(node);
        self.expansion.leave(node);
        if decides(node).is_some() {
            self.around.pop();
        }
    }

    fn token(&mut self, token: &SyntaxToken) {
        self.weights.token(token);
        self.expansion.token(token);
        let kind = token.kind();
        match kind {
            SyntaxKind::IDENT => self.identifier(token),
            SyntaxKind::STRING if token.parent().is_some_and(|holder| holder.kind() == SyntaxKind::TOKEN_TREE) => self.captures(token.text()),
            _ => {}
        }
        if is_comment(kind) {
            return;
        }
        self.whole.feed(token.text());
        if !self.left_out() {
            self.declarations.feed(token.text());
        }
    }

    fn identifier(&mut self, token: &SyntaxToken) {
        self.spelled.insert(token.text().to_owned());
        if self.left_out() {
            self.written.identifier(token);
        }
    }

    fn captures(&mut self, literal: &str) {
        for name in captured_names(literal) {
            if self.left_out() {
                self.written.capture(&name);
            }
            self.spelled.insert(name);
        }
    }

    fn finish(self) -> Read {
        let Self { declarations, whole, opaque_alias, spelled, written, own, weights, expansion, .. } = self;
        let (expansion, includes) = expansion.finish();
        let texts = weights.finish(&spelled);
        Read { declarations: declarations.value, whole: whole.value, opaque_alias, own, spelled, written: written.finish(), texts, expansion, includes }
    }
}

/// A function that a `serde` attribute names in a string is mentioned: an attribute is part of the
/// declarations.
fn spell_attribute_names(node: &SyntaxNode, spelled: &mut BTreeSet<String>) {
    if node.kind() == SyntaxKind::ATTR {
        spelled.extend(attribute_names::of(node));
    }
}

/// Whether the next token after `token` that is not trivia is `(`: the name is called there. A
/// function that is mentioned without a call, as a pointer, keeps its signature, which the notes
/// of the functions read through the key.
pub(super) fn is_called(token: &SyntaxToken) -> bool {
    let mut next = token.next_token();
    while let Some(candidate) = next.clone().filter(|candidate| is_comment(candidate.kind())) {
        next = candidate.next_token();
    }
    next.is_some_and(|candidate| candidate.kind() == SyntaxKind::L_PAREN)
}

/// Whether `token` names the function or method of a call whose value is awaited right there.
pub(super) fn is_awaited(token: &SyntaxToken) -> bool {
    let call = token.parent().and_then(ast::NameRef::cast).and_then(|name| name.syntax().parent()).and_then(called_by);
    call.and_then(|call| call.parent()).is_some_and(|holder| holder.kind() == SyntaxKind::AWAIT_EXPR)
}

/// The call whose method or callee the name held by `holder` is.
fn called_by(holder: SyntaxNode) -> Option<SyntaxNode> {
    if holder.kind() == SyntaxKind::METHOD_CALL_EXPR {
        return Some(holder);
    }
    let path = ast::PathSegment::cast(holder)?.syntax().parent()?;
    let callee = path.parent().filter(|expression| expression.kind() == SyntaxKind::PATH_EXPR)?;
    let call = ast::CallExpr::cast(callee.parent()?)?;
    (call.expr()?.syntax() == &callee).then(|| call.syntax().clone())
}

/// Whitespace and every kind of comment; a doc comment says nothing the facts read.
pub(super) fn is_comment(kind: SyntaxKind) -> bool {
    kind.is_trivia() || matches!(kind, SyntaxKind::OUTER_DOC_COMMENT | SyntaxKind::INNER_DOC_COMMENT)
}

/// Whether `node` decides that its text is kept: true for an `impl` and a macro definition, whose
/// effect reaches the other files from wherever they are written, false for a function body that no
/// other file reads, and none for every other node.
fn decides(node: &SyntaxNode) -> Option<bool> {
    match node.kind() {
        SyntaxKind::IMPL | SyntaxKind::MACRO_RULES | SyntaxKind::MACRO_DEF => Some(true),
        SyntaxKind::BLOCK_EXPR => node.parent().and_then(ast::Fn::cast).filter(|function| !is_read_elsewhere(function)).map(|_| false),
        _ => None,
    }
}

/// Whether the type or value of `function` comes out of its body: see the module documentation.
fn is_read_elsewhere(function: &ast::Fn) -> bool {
    let evaluated = function.const_token().is_some() || function.syntax().parent().and_then(|list| list.parent()).and_then(ast::Impl::cast).is_some_and(|owner| owner.const_token().is_some());
    let returned = function.ret_type().is_some_and(|ret| ret.syntax().descendants().any(|part| matches!(part.kind(), SyntaxKind::IMPL_TRAIT_TYPE | SyntaxKind::MACRO_TYPE)));
    evaluated || returned
}

/// Whether `node` is a type alias, free or associated, of a type that holds `impl Trait`.
fn is_opaque_alias(node: &SyntaxNode) -> bool {
    node.kind() == SyntaxKind::TYPE_ALIAS && node.descendants().any(|part| part.kind() == SyntaxKind::IMPL_TRAIT_TYPE)
}

/// The name an item declares, and the name an import brings in.
fn declared_name(node: &SyntaxNode, own: &mut BTreeSet<String>) {
    if let Some(name) = ast::Name::cast(node.clone()) {
        let item = name.syntax().parent().map(|parent| parent.kind());
        let declares = matches!(
            item,
            Some(
                SyntaxKind::FN
                    | SyntaxKind::STRUCT
                    | SyntaxKind::ENUM
                    | SyntaxKind::UNION
                    | SyntaxKind::CONST
                    | SyntaxKind::STATIC
                    | SyntaxKind::TRAIT
                    | SyntaxKind::TYPE_ALIAS
                    | SyntaxKind::MODULE
                    | SyntaxKind::MACRO_RULES
                    | SyntaxKind::MACRO_DEF
                    | SyntaxKind::RENAME
            )
        );
        if declares && (at_module_level(name.syntax()) || is_method(name.syntax())) {
            own.insert(name.text().to_string());
        }
    } else if let Some(tree) = ast::UseTree::cast(node.clone())
        && tree.use_tree_list().is_none()
        && let Some(segment) = tree.path().and_then(|path| path.segment())
        && let Some(name) = segment.name_ref()
        && at_module_level(tree.syntax())
    {
        own.insert(name.text().to_string());
    }
}

/// Whether `node` names a function of an `impl` block, which another file reaches as `Type::name`
/// or `value.name()`, and whose parameters the notes of `needless-pass-by-*` read the uses of.
fn is_method(node: &SyntaxNode) -> bool {
    node.parent().is_some_and(|function| function.kind() == SyntaxKind::FN)
        && node.ancestors().nth(2).is_some_and(|list| list.kind() == SyntaxKind::ASSOC_ITEM_LIST)
        && node.ancestors().nth(IMPL_ANCESTOR_DEPTH).is_some_and(|owner| owner.kind() == SyntaxKind::IMPL)
}

/// Whether the item that `node` names, or the `use` that holds it, is declared in a module: an item
/// inside a function body or an `impl` or `trait` cannot be named from another file, and the facts
/// do not decide a method.
fn at_module_level(node: &SyntaxNode) -> bool {
    node.ancestors()
        .find(|ancestor| ast::Item::can_cast(ancestor.kind()))
        .and_then(|item| item.parent())
        .is_some_and(|parent| matches!(parent.kind(), SyntaxKind::SOURCE_FILE | SyntaxKind::ITEM_LIST))
}

/// A 64-bit FNV-1a hash of what is fed to it; it keys a cache, so it only needs to tell inputs apart.
pub(super) struct Fnv {
    value: u64,
}

impl Default for Fnv {
    fn default() -> Self {
        Self { value: 0xcbf2_9ce4_8422_2325 }
    }
}

impl Fnv {
    pub(super) fn value(&self) -> u64 {
        self.value
    }

    pub(super) fn byte(&mut self, byte: u8) {
        self.value = (self.value ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
    }

    /// Text followed by a separator, so that two lists of texts do not hash alike.
    pub(super) fn feed(&mut self, text: &str) {
        text.bytes().for_each(|byte| self.byte(byte));
        self.byte(0);
    }

    pub(super) fn number(&mut self, number: u64) {
        number.to_le_bytes().into_iter().for_each(|byte| self.byte(byte));
    }

    fn finish(&self) -> String {
        format!("{:016x}", self.value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(files: &[(&str, &str)]) -> Surfaces {
        Surfaces::new(files.iter().map(|(path, text)| ((*path).to_owned(), read(text))).collect(), &BTreeMap::new(), "std")
    }

    #[test]
    fn a_read_kept_as_text_gives_the_same_keys_and_garbage_gives_none() {
        let text = "use std::rc::Rc;\n\npub fn helper(r: Rc<u8>) -> u8 {\n    crate::a::go;\n    *r\n}\n";
        let kept = Read::decode(&read(text).encode()).expect("a kept read");
        let (fresh, restored) = (Surfaces::new(vec![("a.rs".into(), read(text))], &BTreeMap::new(), "std"), Surfaces::new(vec![("a.rs".into(), kept)], &BTreeMap::new(), "std"));
        assert_eq!((fresh.global(), fresh.of("a.rs", &Marks::default())), (restored.global(), restored.of("a.rs", &Marks::default())));
        assert!(Read::decode("{\"d\":\"x\"}").is_none());
        assert!(Read::decode("not json").is_none());
    }

    const OWNER: (&str, &str) = ("src/a.rs", "pub(crate) fn helper() -> u8 {\n    1\n}\n");

    #[test]
    fn a_body_edit_in_one_file_keeps_the_keys_of_every_file() {
        let before = keys(&[OWNER, ("src/b.rs", "fn go() {\n    let _ = 1;\n}\n")]);
        let after = keys(&[OWNER, ("src/b.rs", "fn go() {\n    let _ = 2;\n}\n")]);
        assert_eq!(before.of("src/a.rs", &Marks::default()), after.of("src/a.rs", &Marks::default()));
        assert_eq!(before.of("src/b.rs", &Marks::default()), after.of("src/b.rs", &Marks::default()));
    }

    #[test]
    fn a_call_that_becomes_a_function_pointer_changes_only_the_key_of_the_declaring_file() {
        let called = keys(&[OWNER, ("src/b.rs", "fn go() {\n    crate::a::helper();\n}\n")]);
        let pointed = keys(&[OWNER, ("src/b.rs", "fn go() {\n    let _ = crate::a::helper;\n}\n")]);
        let spaced = keys(&[OWNER, ("src/b.rs", "fn go() {\n    crate::a::helper /* x */ ();\n}\n")]);
        assert_ne!(called.of("src/a.rs", &Marks::default()), pointed.of("src/a.rs", &Marks::default()));
        assert_eq!(called.of("src/a.rs", &Marks::default()), spaced.of("src/a.rs", &Marks::default()));
        assert_eq!(called.of("src/b.rs", &Marks::default()), pointed.of("src/b.rs", &Marks::default()));
    }

    #[test]
    fn a_body_that_starts_using_an_item_of_another_file_changes_only_that_files_key() {
        let before = keys(&[OWNER, ("src/b.rs", "fn go() {}\n"), ("src/c.rs", "fn other() {}\n")]);
        let after = keys(&[OWNER, ("src/b.rs", "fn go() {\n    crate::a::helper();\n}\n"), ("src/c.rs", "fn other() {}\n")]);
        assert_ne!(before.of("src/a.rs", &Marks::default()), after.of("src/a.rs", &Marks::default()));
        assert_eq!(before.of("src/c.rs", &Marks::default()), after.of("src/c.rs", &Marks::default()));
    }

    #[test]
    fn a_doc_comment_edit_keeps_every_key() {
        let before = keys(&[("src/a.rs", "/// Counts.\npub(crate) fn helper() -> u8 {\n    1\n}\n"), ("src/b.rs", "fn go() {}\n")]);
        let after = keys(&[("src/a.rs", "/// Counts the things.\n//! inner\npub(crate) fn helper() -> u8 {\n    1\n}\n"), ("src/b.rs", "fn go() {}\n")]);
        assert_eq!(before.of("src/b.rs", &Marks::default()), after.of("src/b.rs", &Marks::default()));
    }

    #[test]
    fn the_body_of_a_const_function_is_part_of_the_declarations() {
        let user = ("src/b.rs", "fn go() {}\n");
        let before = keys(&[("src/a.rs", "pub const fn width() -> usize {\n    4\n}\n"), user]);
        let after = keys(&[("src/a.rs", "pub const fn width() -> usize {\n    8\n}\n"), user]);
        assert_ne!(before.of("src/b.rs", &Marks::default()), after.of("src/b.rs", &Marks::default()));
    }

    #[test]
    fn a_signature_edit_changes_every_key() {
        let before = keys(&[OWNER, ("src/b.rs", "fn go() {}\n")]);
        let after = keys(&[("src/a.rs", "pub(crate) fn helper() -> u16 {\n    1\n}\n"), ("src/b.rs", "fn go() {}\n")]);
        assert_ne!(before.of("src/b.rs", &Marks::default()), after.of("src/b.rs", &Marks::default()));
    }

    #[test]
    fn an_import_spelled_by_another_file_is_part_of_the_key() {
        let owner = ("src/a.rs", "use std::rc::Rc;\n\nmod b;\n");
        let before = keys(&[owner, ("src/b.rs", "fn go() {}\n")]);
        let after = keys(&[owner, ("src/b.rs", "fn go() {\n    let _none: Option<super::Rc<u8>> = None;\n}\n")]);
        assert_ne!(before.of("src/a.rs", &Marks::default()), after.of("src/a.rs", &Marks::default()));
    }

    #[test]
    fn a_macro_defined_in_a_body_and_exported_is_part_of_the_declarations() {
        let user = ("src/b.rs", "fn go() {}\n");
        let defines = |text: &str| ("src/a.rs", format!("fn setup() {{\n    #[macro_export]\n    macro_rules! make {{\n        () => {{ {text} }};\n    }}\n}}\n"));
        let before = keys(&[(defines("1u8").0, &defines("1u8").1), user]);
        let after = keys(&[(defines("2u8").0, &defines("2u8").1), user]);
        assert_ne!(before.of("src/b.rs", &Marks::default()), after.of("src/b.rs", &Marks::default()));
    }

    #[test]
    fn an_impl_block_written_in_a_body_is_part_of_the_declarations() {
        let user = ("src/b.rs", "fn go() {}\n");
        let before = keys(&[("src/a.rs", "fn setup() {\n    impl Copy for P {}\n}\n"), user]);
        let after = keys(&[("src/a.rs", "fn setup() {\n    impl Send for P {}\n}\n"), user]);
        assert_ne!(before.of("src/b.rs", &Marks::default()), after.of("src/b.rs", &Marks::default()));
    }

    #[test]
    fn a_local_item_other_than_an_impl_or_a_macro_stays_out_of_the_declarations() {
        let user = ("src/b.rs", "fn go() {}\n");
        let before = keys(&[("src/a.rs", "fn setup() {\n    struct Local(u8);\n    let _ = Local(1);\n}\n"), user]);
        let after = keys(&[("src/a.rs", "fn setup() {\n    struct Local(u16);\n    let _ = Local(2);\n}\n"), user]);
        assert_eq!(before.of("src/b.rs", &Marks::default()), after.of("src/b.rs", &Marks::default()));
    }

    /// Whether an edit of `src/a.rs` from `before` to `after` changes the key of another file.
    fn reaches_others(before: &str, after: &str) -> bool {
        let user = ("src/b.rs", "fn go() {}\n");
        keys(&[("src/a.rs", before), user]).of("src/b.rs", &Marks::default()) != keys(&[("src/a.rs", after), user]).of("src/b.rs", &Marks::default())
    }

    /// `text` with `@` replaced by `1`, then by `2`.
    fn edit_reaches_others(text: &str) -> bool {
        reaches_others(&text.replace('@', "1"), &text.replace('@', "2"))
    }

    #[test]
    fn a_body_that_no_other_file_reads_stays_out_of_the_declarations() {
        for text in [
            "impl P {\n    fn get(&self) -> u8 {\n        @\n    }\n}\n",
            "impl T for P {\n    fn get(&self) -> u8 {\n        @\n    }\n}\n",
            "trait T {\n    fn get() -> u8 {\n        @\n    }\n}\n",
            "fn setup() {\n    impl P {\n        fn get() -> u8 {\n            @\n        }\n    }\n}\n",
            "fn setup() {\n    impl P {}\n    let _ = @;\n}\n",
            "fn take(x: impl Copy) {\n    let _ = @;\n}\n",
            "async fn get(n: u8) -> u8 {\n    n + @\n}\n",
            "impl P {\n    async fn get() {\n        let _ = @;\n    }\n}\n",
            "gen fn get() -> u8 {\n    yield @;\n}\n",
            "impl P {\n    fn get(&self) {\n        println!(\"{}\", @);\n    }\n}\n",
        ] {
            assert!(!edit_reaches_others(text), "{text}");
        }
    }

    #[test]
    fn what_other_files_see_of_a_method_or_a_local_impl_is_part_of_the_declarations() {
        for text in [
            "impl P {\n    fn get(&self, x: [u8; @]) {}\n}\n",
            "impl<T: A@> P<T> {\n    fn get() {}\n}\n",
            "impl P {\n    #[cfg(x@)]\n    pub(crate) fn get() {}\n}\n",
            "impl P {\n    const WIDTH: usize = @;\n}\n",
            "impl T for P {\n    type Out = [u8; @];\n}\n",
            "fn setup() {\n    impl P {\n        const WIDTH: usize = @;\n    }\n}\n",
            "const WIDTHS: [u8; { let f = || @; f() }] = [];\n",
            "static F: fn() -> u8 = || @;\n",
        ] {
            assert!(edit_reaches_others(text), "{text}");
        }
    }

    #[test]
    fn a_body_that_gives_a_type_or_a_value_is_part_of_the_declarations() {
        for text in [
            "impl P {\n    const fn get() -> u8 {\n        @\n    }\n}\n",
            "const impl T for P {\n    fn get() -> u8 {\n        @\n    }\n}\n",
            "fn get() -> impl Copy {\n    @\n}\n",
            "impl P {\n    fn get() -> Option<impl Copy> {\n        @\n    }\n}\n",
            "trait T {\n    fn get() -> impl Copy {\n        @\n    }\n}\n",
            "async fn get() -> impl Copy {\n    @\n}\n",
            "fn get() -> opaque!() {\n    @\n}\n",
            "type Id = impl Copy;\nfn define() -> Id {\n    @\n}\n",
            "impl I for P {\n    type Item = impl Copy;\n    fn get() -> Self::Item {\n        @\n    }\n}\n",
        ] {
            assert!(edit_reaches_others(text), "{text}");
        }
    }

    #[test]
    fn the_files_that_spell_a_name_are_listed_by_path() {
        let files = keys(&[OWNER, ("src/b.rs", "fn go() {\n    crate::a::helper();\n}\n"), ("src/c.rs", "fn other() {}\n")]);
        assert_eq!(files.spelling("helper").collect::<Vec<_>>(), ["src/a.rs", "src/b.rs"]);
        assert_eq!(files.spelling("missing").count(), 0);
    }

    /// Whether the two bodies write `helper` in the same ways.
    fn written_alike(before: &str, after: &str) -> bool {
        let of = |body: &str| read(&format!("fn go() {{\n    {body}\n}}\n")).written.get("helper").copied();
        assert!(of(before).is_some() && of(after).is_some(), "{before} / {after}");
        of(before) == of(after)
    }

    #[test]
    fn a_name_written_once_more_as_before_or_next_to_other_code_is_written_alike() {
        for (before, after) in [
            ("helper();", "let _ = 1;\n    helper();"),
            ("helper();", "helper();\n    helper();"),
            ("helper();", "{\n        helper();\n    }"),
            ("helper();", "helper /* x */ ();"),
            ("helper();", "helper // x\n    ();"),
            ("helper();", "println!(\"{}\", 2);\n    helper();"),
            ("x.helper();", "y.z().helper();"),
        ] {
            assert!(written_alike(before, after), "{before} / {after}");
        }
    }

    #[test]
    fn a_name_that_can_mean_something_else_is_written_another_way() {
        for (before, after) in [
            ("helper();", "let _f = helper;"),
            ("a::helper();", "b::helper();"),
            ("use a::*;\n    helper();", "use b::*;\n    helper();"),
            ("use a::*;\n    helper();", "{\n        use a::*;\n    }\n    helper();"),
            ("helper();\n    let helper = 1;", "let helper = 1;\n    helper();"),
            ("if let Some(helper) = x {\n        helper();\n    }", "if let Some(helper) = x {\n    } else {\n        helper();\n    }"),
            ("struct S;\n    S::helper();", "type S = T;\n    S::helper();"),
            ("bind!(helper);\n    helper();", "helper();\n    bind!(helper);"),
            ("vec![helper];", "unknown![helper];"),
            ("Hooks { helper };", "Hooks { open: helper };"),
            ("let helper = 1;\n    fn inner() {\n        let _f = helper;\n    }", "let helper = 1;\n    fn inner() {}\n    let _f = helper;"),
            ("let helper = 1;\n    const F: () = {\n        let _f = helper;\n    };", "let helper = 1;\n    const F: () = {};\n    let _f = helper;"),
        ] {
            assert!(!written_alike(before, after), "{before} / {after}");
        }
    }

    #[test]
    fn a_format_capture_spells_its_name() {
        assert!(read("fn go() {\n    println!(\"{helper:?} {{other}}\");\n}\n").spelled.contains("helper"));
        assert!(!read("fn go() {\n    println!(\"{helper:?} {{other}}\");\n}\n").spelled.contains("other"));
    }

    /// Only a body that is left out marks what it mentions, in the keys of the files that own it.
    #[test]
    fn a_body_marks_the_keys_of_the_files_whose_names_it_mentions_only_when_it_is_left_out() {
        let other = ("src/c.rs", "pub(crate) fn other() {}\n");
        let body = format!("fn go() {{\n    crate::a::helper();\n{}}}\n", "    x + 1;\n".repeat(2001));
        let surfaces = keys(&[OWNER, ("src/b.rs", &body), other]);
        let kept = surfaces.marks(&BTreeMap::new());
        let over = surfaces.marks(&BTreeMap::from([("src/b.rs".to_owned(), surfaces.heavy()["src/b.rs"].starts.clone())]));
        assert_ne!(surfaces.of("src/a.rs", &kept), surfaces.of("src/a.rs", &over));
        assert_eq!(surfaces.of("src/c.rs", &kept), surfaces.of("src/c.rs", &over), "no name of it is mentioned there");
        let within = keys(&[OWNER, ("src/b.rs", "fn go() {\n    crate::a::helper();\n}\n"), other]);
        assert_eq!(within.of("src/a.rs", &Marks::default()), surfaces.of("src/a.rs", &kept), "a candidate that is kept");
    }

    #[test]
    fn a_body_with_an_include_that_could_be_left_out_is_in_the_key_of_every_file() {
        let of = |value: u8| keys(&[OWNER, ("src/b.rs", &format!("fn go() {{\n    include!(\"part.rs\");\n    let _ = {value};\n}}\n"))]);
        assert_ne!(of(1).global(), of(2).global());
    }

    /// The digest of what expands macros, of `text` beside [`OWNER`].
    fn macros(text: &str) -> String {
        keys(&[OWNER, ("src/b.rs", text)]).macros().to_owned()
    }

    #[test]
    fn the_digest_of_the_macros_follows_only_what_an_expansion_reads() {
        let base = "mod a;\nfn go() {\n    one!();\n}\n";
        let kept = |text: &str| assert_eq!(macros(base), macros(text), "{text}");
        kept("mod a;\n// words\nfn go(x: u8) -> u8 {\n    two!(x)\n}\nfn more() {}\nstruct S;\nimpl S {\n    fn f() {}\n}\nconst C: u8 = 1;\n");
        let changed = |text: &str| assert_ne!(macros(base), macros(text), "{text}");
        changed("mod a;\nmacro_rules! m {\n    () => {};\n}\nfn go() {\n    one!();\n}\n");
        changed("mod a;\nfn go() {\n    macro_rules! m {\n        () => {};\n    }\n}\n");
        changed("mod a;\nfn go() {\n    use crate::a::one;\n    one!();\n}\n");
        changed("#[macro_use]\nmod a;\n");
        changed("mod a;\nextern crate alloc;\n");
        changed("mod a;\nimpl S {\n    items!();\n}\n");
        changed("mod a;\nitems!();\n");
        changed("mod a;\n#[proc_macro]\npub fn go(input: TokenStream) -> TokenStream {\n    input\n}\n");
    }

    #[test]
    fn with_an_include_in_a_body_the_digest_of_the_macros_follows_every_text() {
        let body = |value: u8| format!("fn go() {{\n    include!(\"part.rs\");\n    let _ = {value};\n}}\n");
        assert_ne!(macros(&body(1)), macros(&body(2)));
        assert_eq!(macros("fn go() {\n    let _ = 1;\n}\n"), macros("fn go() {\n    let _ = 2;\n}\n"));
    }

    #[test]
    fn a_path_the_project_does_not_hold_has_no_key() {
        assert_eq!(keys(&[OWNER]).of("src/missing.rs", &Marks::default()), "");
    }
}
