//! What the facts of one file read of the other files of the project, as a key (#1273).
//!
//! The facts of a file (an import nothing uses, an item nothing uses, a `Copy` receiver) depend on
//! two things in other files, and only on those:
//!
//! 1. the declarations: every item with its signature, visibility, attributes, `use`, `mod` and
//!    macro definitions, the manifests, the paths of the files and the toolchain's sources. That is
//!    the text of each file with the bodies of its functions left out, hashed once for the project
//!    ([`Surfaces::global`]); a body edit leaves it as it was.
//! 2. the uses: whether another file spells a name that this file declares or imports. That is,
//!    for each such name, the files that spell it ([`Surfaces::of`]); the file itself is among them,
//!    which changes nothing, since an edit of its own text changes its key anyway. A spelling is any identifier
//!    token, in a body or in a macro, so it includes every use the analyzer could find.
//!
//! A file's key is the declarations digest with its own uses, so an edit that adds or removes the
//! last use of an item of this file in another file changes this file's key and no other.
//!
//! Three things written inside a function body are still seen by the other files, so their text is
//! part of the declarations: an `impl` block (a trait is implemented for the whole crate wherever
//! the block is written), a `macro_rules!` definition (`#[macro_export]` publishes it at the crate
//! root from any depth) and a macro 2.0 definition.
use ra_ap_syntax::{AstNode, Edition, NodeOrToken, SourceFile, SyntaxKind, WalkEvent, ast};
use std::collections::{BTreeMap, BTreeSet};

/// One file read: its declarations hash, the names it declares or imports and every name it spells.
pub(super) struct Read {
    declarations: u64,
    own: BTreeSet<String>,
    spelled: BTreeSet<String>,
}

/// The keys of every file of a project.
pub(super) struct Surfaces {
    global: String,
    paths: Vec<String>,
    own: Vec<BTreeSet<String>>,
    /// A digest of the files, by position in `paths`, that spell each name.
    spelling: BTreeMap<String, u64>,
    /// The positions in `paths` of the files that spell each name, to look a name up in them only.
    spellers: BTreeMap<String, Vec<u32>>,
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
        let mut spelling: BTreeMap<String, Fnv> = BTreeMap::new();
        let mut spellers: BTreeMap<String, Vec<u32>> = BTreeMap::new();
        for (index, (path, read)) in reads.iter().enumerate() {
            hash.feed(path);
            hash.number(read.declarations);
            for name in &read.spelled {
                spelling.entry(name.clone()).or_default().number(index as u64);
                spellers.entry(name.clone()).or_default().push(index as u32);
            }
        }
        let spelling = spelling.into_iter().map(|(name, files)| (name, files.value)).collect();
        let (paths, reads): (Vec<String>, Vec<Read>) = reads.into_iter().unzip();
        Self { global: hash.finish(), paths, own: reads.into_iter().map(|read| read.own).collect(), spelling, spellers }
    }

    /// What every file reads of the declarations of the project: a digest of all of them, the
    /// manifests and the toolchain.
    pub(super) fn global(&self) -> &str {
        &self.global
    }

    /// The paths of the files that spell `name` as an identifier anywhere, in a body or a macro.
    pub(super) fn spelling(&self, name: &str) -> impl Iterator<Item = &str> {
        self.spellers.get(name).into_iter().flatten().map(|index| self.paths[*index as usize].as_str())
    }

    /// The key of the facts of the file at `path`; empty for a path the project does not hold.
    pub(super) fn of(&self, path: &str) -> String {
        let Ok(index) = self.paths.binary_search_by(|candidate| candidate.as_str().cmp(path)) else { return String::new() };
        let mut hash = Fnv::default();
        hash.feed(&self.global);
        for name in &self.own[index] {
            hash.feed(name);
            hash.number(self.spelling.get(name).copied().unwrap_or_default());
        }
        hash.finish()
    }
}

/// Reads one file.
pub(super) fn read(text: &str) -> Read {
    let tree = SourceFile::parse(text, Edition::CURRENT).tree();
    let mut hash = Fnv::default();
    let mut spelled = BTreeSet::new();
    let mut own = BTreeSet::new();
    let mut in_body = 0_usize;
    let mut in_leaking = 0_usize;
    for event in tree.syntax().preorder_with_tokens() {
        match event {
            WalkEvent::Enter(NodeOrToken::Node(node)) => {
                if is_function_body(&node) {
                    in_body += 1;
                }
                if leaks_out_of_a_body(&node) {
                    in_leaking += 1;
                }
                declared_name(&node, &mut own);
            }
            WalkEvent::Leave(NodeOrToken::Node(node)) => {
                if is_function_body(&node) {
                    in_body -= 1;
                }
                if leaks_out_of_a_body(&node) {
                    in_leaking -= 1;
                }
            }
            WalkEvent::Enter(NodeOrToken::Token(token)) => {
                let kind = token.kind();
                if kind == SyntaxKind::IDENT {
                    spelled.insert(token.text().to_owned());
                }
                if (in_body == 0 || in_leaking > 0) && !is_comment(kind) {
                    hash.feed(token.text());
                }
            }
            WalkEvent::Leave(NodeOrToken::Token(_)) => {}
        }
    }
    Read { declarations: hash.value, own, spelled }
}

/// Whitespace and every kind of comment; a doc comment says nothing the facts read.
fn is_comment(kind: SyntaxKind) -> bool {
    kind.is_trivia() || matches!(kind, SyntaxKind::OUTER_DOC_COMMENT | SyntaxKind::INNER_DOC_COMMENT)
}

/// An item whose effect reaches the other files from wherever it is written.
fn leaks_out_of_a_body(node: &ra_ap_syntax::SyntaxNode) -> bool {
    matches!(node.kind(), SyntaxKind::IMPL | SyntaxKind::MACRO_RULES | SyntaxKind::MACRO_DEF)
}

/// The text of a file with the body of every function left empty and the comments left out: what the
/// declarations of the project are made of, and a fraction of its size to parse again.
pub(super) fn skeleton(text: &str) -> String {
    let tree = SourceFile::parse(text, Edition::CURRENT).tree();
    let mut out = String::with_capacity(text.len() / 3);
    let mut in_body = 0_usize;
    for event in tree.syntax().preorder_with_tokens() {
        match event {
            WalkEvent::Enter(NodeOrToken::Node(node)) if is_function_body(&node) => {
                if in_body == 0 {
                    out.push_str("{}");
                }
                in_body += 1;
            }
            WalkEvent::Leave(NodeOrToken::Node(node)) if is_function_body(&node) => in_body -= 1,
            WalkEvent::Enter(NodeOrToken::Token(token)) if in_body == 0 => {
                if is_comment(token.kind()) {
                    out.push(' ');
                } else {
                    out.push_str(token.text());
                }
            }
            _ => {}
        }
    }
    out
}

fn is_function_body(node: &ra_ap_syntax::SyntaxNode) -> bool {
    node.kind() == SyntaxKind::BLOCK_EXPR && node.parent().is_some_and(|parent| parent.kind() == SyntaxKind::FN)
}

/// The name an item declares, and the name an import brings in.
fn declared_name(node: &ra_ap_syntax::SyntaxNode, own: &mut BTreeSet<String>) {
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
        if declares && at_module_level(name.syntax()) {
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

/// Whether the item that `node` names, or the `use` that holds it, is declared in a module: an item
/// inside a function body or an `impl` or `trait` cannot be named from another file, and the facts
/// do not decide a method.
fn at_module_level(node: &ra_ap_syntax::SyntaxNode) -> bool {
    node.ancestors()
        .find(|ancestor| ast::Item::can_cast(ancestor.kind()))
        .and_then(|item| item.parent())
        .is_some_and(|parent| matches!(parent.kind(), SyntaxKind::SOURCE_FILE | SyntaxKind::ITEM_LIST))
}

/// A 64-bit FNV-1a hash of what is fed to it; it keys a cache, so it only needs to tell inputs apart.
struct Fnv {
    value: u64,
}

impl Default for Fnv {
    fn default() -> Self {
        Self { value: 0xcbf2_9ce4_8422_2325 }
    }
}

impl Fnv {
    fn byte(&mut self, byte: u8) {
        self.value = (self.value ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
    }

    /// Text followed by a separator, so that two lists of texts do not hash alike.
    fn feed(&mut self, text: &str) {
        text.bytes().for_each(|byte| self.byte(byte));
        self.byte(0);
    }

    fn number(&mut self, number: u64) {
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

    const OWNER: (&str, &str) = ("src/a.rs", "pub(crate) fn helper() -> u8 {\n    1\n}\n");

    #[test]
    fn a_body_edit_in_one_file_keeps_the_keys_of_every_file() {
        let before = keys(&[OWNER, ("src/b.rs", "fn go() {\n    let _ = 1;\n}\n")]);
        let after = keys(&[OWNER, ("src/b.rs", "fn go() {\n    let _ = 2;\n}\n")]);
        assert_eq!(before.of("src/a.rs"), after.of("src/a.rs"));
        assert_eq!(before.of("src/b.rs"), after.of("src/b.rs"));
    }

    #[test]
    fn a_body_that_starts_using_an_item_of_another_file_changes_only_that_files_key() {
        let before = keys(&[OWNER, ("src/b.rs", "fn go() {}\n"), ("src/c.rs", "fn other() {}\n")]);
        let after = keys(&[OWNER, ("src/b.rs", "fn go() {\n    crate::a::helper();\n}\n"), ("src/c.rs", "fn other() {}\n")]);
        assert_ne!(before.of("src/a.rs"), after.of("src/a.rs"));
        assert_eq!(before.of("src/c.rs"), after.of("src/c.rs"));
    }

    #[test]
    fn a_doc_comment_edit_keeps_every_key() {
        let before = keys(&[("src/a.rs", "/// Counts.\npub(crate) fn helper() -> u8 {\n    1\n}\n"), ("src/b.rs", "fn go() {}\n")]);
        let after = keys(&[("src/a.rs", "/// Counts the things.\n//! inner\npub(crate) fn helper() -> u8 {\n    1\n}\n"), ("src/b.rs", "fn go() {}\n")]);
        assert_eq!(before.of("src/b.rs"), after.of("src/b.rs"));
    }

    #[test]
    fn a_signature_edit_changes_every_key() {
        let before = keys(&[OWNER, ("src/b.rs", "fn go() {}\n")]);
        let after = keys(&[("src/a.rs", "pub(crate) fn helper() -> u16 {\n    1\n}\n"), ("src/b.rs", "fn go() {}\n")]);
        assert_ne!(before.of("src/b.rs"), after.of("src/b.rs"));
    }

    #[test]
    fn an_import_spelled_by_another_file_is_part_of_the_key() {
        let owner = ("src/a.rs", "use std::rc::Rc;\n\nmod b;\n");
        let before = keys(&[owner, ("src/b.rs", "fn go() {}\n")]);
        let after = keys(&[owner, ("src/b.rs", "fn go() {\n    let _none: Option<super::Rc<u8>> = None;\n}\n")]);
        assert_ne!(before.of("src/a.rs"), after.of("src/a.rs"));
    }

    #[test]
    fn a_macro_defined_in_a_body_and_exported_is_part_of_the_declarations() {
        let user = ("src/b.rs", "fn go() {}\n");
        let defines = |text: &str| ("src/a.rs", format!("fn setup() {{\n    #[macro_export]\n    macro_rules! make {{\n        () => {{ {text} }};\n    }}\n}}\n"));
        let before = keys(&[(defines("1u8").0, &defines("1u8").1), user]);
        let after = keys(&[(defines("2u8").0, &defines("2u8").1), user]);
        assert_ne!(before.of("src/b.rs"), after.of("src/b.rs"));
    }

    #[test]
    fn an_impl_block_written_in_a_body_is_part_of_the_declarations() {
        let user = ("src/b.rs", "fn go() {}\n");
        let before = keys(&[("src/a.rs", "fn setup() {\n    impl Copy for P {}\n}\n"), user]);
        let after = keys(&[("src/a.rs", "fn setup() {\n    impl Send for P {}\n}\n"), user]);
        assert_ne!(before.of("src/b.rs"), after.of("src/b.rs"));
    }

    #[test]
    fn a_local_item_other_than_an_impl_or_a_macro_stays_out_of_the_declarations() {
        let user = ("src/b.rs", "fn go() {}\n");
        let before = keys(&[("src/a.rs", "fn setup() {\n    struct Local(u8);\n    let _ = Local(1);\n}\n"), user]);
        let after = keys(&[("src/a.rs", "fn setup() {\n    struct Local(u16);\n    let _ = Local(2);\n}\n"), user]);
        assert_eq!(before.of("src/b.rs"), after.of("src/b.rs"));
    }

    #[test]
    fn the_skeleton_of_a_file_keeps_its_declarations_and_empties_every_body() {
        let text = "/// docs\nuse std::rc::Rc;\n\npub struct P(u8);\n\nimpl P {\n    #[must_use]\n    pub fn get(&self) -> u8 {\n        let nested = || 1;\n        fn inner() {}\n        self.0 + nested()\n    }\n}\n";
        let skeleton = skeleton(text);
        assert!(skeleton.contains("use std::rc::Rc;") && skeleton.contains("pub fn get(&self) -> u8 {}") && skeleton.contains("#[must_use]"));
        assert!(!skeleton.contains("nested") && !skeleton.contains("docs"), "{skeleton}");
    }

    #[test]
    fn the_files_that_spell_a_name_are_listed_by_path() {
        let files = keys(&[OWNER, ("src/b.rs", "fn go() {\n    crate::a::helper();\n}\n"), ("src/c.rs", "fn other() {}\n")]);
        assert_eq!(files.spelling("helper").collect::<Vec<_>>(), ["src/a.rs", "src/b.rs"]);
        assert_eq!(files.spelling("missing").count(), 0);
    }

    #[test]
    fn a_path_the_project_does_not_hold_has_no_key() {
        assert_eq!(keys(&[OWNER]).of("src/missing.rs"), "");
    }
}
