//! What several Kotlin check families read: the tokens with comments, modifier keywords, statement
//! lists, and the links between KDoc comments and declarations.
use std::collections::{BTreeSet, HashMap, HashSet};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::check::{COMMENT_KIND, first_leaf, text};

/// The kind of a newline token of the Kotlin grammar.
pub const NEWLINE: &str = "NL";
/// The kind of a statement list.
pub const STATEMENTS: &str = "statements";
const STATEMENT: &str = "statement";
const TEXT: &str = "text";
const KDOC_OPEN: &str = "/**";
const EMPTY_BLOCK: &str = "/**/";
const BLOCK_START: &str = "/*";
const EOL_START: &str = "//";
const NOT_PUBLIC: [&str; 3] = ["private", "protected", "internal"];
const MODIFIER_LISTS: [&str; 2] = ["modifierList", "functionModifierList"];

/// The kinds of the declarations that a KDoc comment documents.
pub const DECLARATIONS: [&str; 7] = [
    "classDeclaration",
    "objectDeclaration",
    "functionDeclaration",
    "propertyDeclaration",
    "secondaryConstructor",
    "typeAlias",
    "enumEntry",
];
const STARTS: [&str; 11] = [
    "modifierList",
    "annotation",
    "classDeclaration",
    "objectDeclaration",
    "companionObject",
    "functionDeclaration",
    "propertyDeclaration",
    "secondaryConstructor",
    "typeAlias",
    "enumEntry",
    "classParameter",
];
const KEYWORDS_BEFORE_DECLARATIONS: [&str; 2] = ["package", "import"];

/// The leaves of `root` that carry text, comments included, in source order.
#[must_use]
pub fn tokens(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut out = Vec::new();
    collect(root, &mut out);
    out
}

fn collect<'a>(node: &'a SyntaxNode, out: &mut Vec<&'a SyntaxNode>) {
    if node.children.is_empty() {
        if node.fields.contains_key(TEXT) {
            out.push(node);
        }
        return;
    }
    node.children.iter().for_each(|child| collect(child, out));
}

/// The text field of `node`, or the empty text.
#[must_use]
pub fn text_of(node: &SyntaxNode) -> &str {
    node.fields.get(TEXT).map_or("", String::as_str)
}

/// Whether `node` is a comment of any kind.
#[must_use]
pub fn is_comment(node: &SyntaxNode) -> bool {
    node.kind == COMMENT_KIND
}

/// Whether `node` is a KDoc comment, the `/** ... */` form.
#[must_use]
pub fn is_kdoc(node: &SyntaxNode) -> bool {
    let text = text_of(node);
    is_comment(node) && text.starts_with(KDOC_OPEN) && text != EMPTY_BLOCK
}

/// Whether `comment` is a block comment that is not a KDoc.
#[must_use]
pub fn is_block(comment: &SyntaxNode) -> bool {
    text_of(comment).starts_with(BLOCK_START) && !is_kdoc(comment)
}

/// Whether `comment` is an end-of-line comment.
#[must_use]
pub fn is_eol(comment: &SyntaxNode) -> bool {
    text_of(comment).starts_with(EOL_START)
}

/// The comment type that the consecutive-comment rule compares: kdoc, block or eol.
#[must_use]
pub fn comment_type(comment: &SyntaxNode) -> &'static str {
    if is_kdoc(comment) {
        "kdoc"
    } else if is_block(comment) {
        "block"
    } else {
        "eol"
    }
}

/// The start of the file, which ktlint reports for file-level rules.
#[must_use]
pub fn file_start() -> Span {
    Span::NOWHERE
}

/// Whether no modifier of `declaration` narrows its visibility.
#[must_use]
pub fn is_public(declaration: &SyntaxNode) -> bool {
    has_no_modifier(declaration, &NOT_PUBLIC)
}

/// Whether `declaration` has none of the modifier keywords in `words`.
#[must_use]
pub fn has_no_modifier(declaration: &SyntaxNode, words: &[&str]) -> bool {
    declaration
        .children
        .iter()
        .filter(|child| MODIFIER_LISTS.contains(&child.kind.as_str()))
        .flat_map(|modifiers| ward_analysis_engine::domain::check::leaves(modifiers))
        .all(|leaf| !words.contains(&text_of(leaf)))
}

/// The statement children of a `statements` node, without the separators.
#[must_use]
pub fn statements(list: &SyntaxNode) -> Vec<&SyntaxNode> {
    list.children
        .iter()
        .filter(|c| c.kind == STATEMENT)
        .collect()
}

/// Follows the single-child chain below `statement` to the first node of `kind`, or stops at the
/// first node with more than one child.
#[must_use]
pub fn expression<'a>(statement: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    let mut current = statement;
    while current.kind != kind {
        if current.children.len() != 1 {
            return None;
        }
        current = &current.children[0];
    }
    Some(current)
}

/// The first name below `node`: the token of its first `simpleIdentifier`. A soft keyword such as
/// `value` is a name there, with its own token kind.
#[must_use]
pub fn first_name(node: &SyntaxNode) -> Option<&SyntaxNode> {
    first_descendant(node, "simpleIdentifier").and_then(first_leaf)
}

/// The first descendant of `node` of `kind`, in source order, `node` excluded.
#[must_use]
pub fn first_descendant<'a>(node: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    node.children.iter().find_map(|c| {
        if c.kind == kind {
            Some(c)
        } else {
            first_descendant(c, kind)
        }
    })
}

/// The children of `node` of `kind`.
#[must_use]
pub fn children_of<'a>(node: &'a SyntaxNode, kind: &str) -> Vec<&'a SyntaxNode> {
    node.children.iter().filter(|c| c.kind == kind).collect()
}

fn walk_descendants<'a>(node: &'a SyntaxNode, out: &mut Vec<&'a SyntaxNode>) {
    for child in &node.children {
        out.push(child);
        walk_descendants(child, out);
    }
}

/// The descendants of `node` in source order (pre-order), `node` excluded.
#[must_use]
pub fn descendants(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut out = Vec::new();
    walk_descendants(node, &mut out);
    out
}

/// The name of a function with its receiver type: an extension is not an overload of a member, or of
/// an extension of another type.
#[must_use]
pub fn overload_name(function: &SyntaxNode) -> String {
    let mut receiver = String::new();
    for pair in function.children.windows(2) {
        let is_receiver =
            pair[0].kind == "receiverType" || (pair[0].kind == "type" && text(&pair[1]) == ".");
        if is_receiver {
            receiver = text(&pair[0]);
        }
    }
    let plain = children_of(function, "identifier")
        .first()
        .and_then(|name| first_name(name))
        .map_or("", text_of);
    format!("{receiver}.{plain}")
}

/// Links the KDoc comments of a Kotlin tree to the declarations around them. The parser places a
/// comment among the children of the node that precedes it, so the links follow the order of the
/// leaves in the source, not the order of the siblings.
pub struct KotlinDocs<'a> {
    leaves: Vec<&'a SyntaxNode>,
    index_by_offset: HashMap<usize, usize>,
    starts: HashSet<usize>,
}

impl<'a> KotlinDocs<'a> {
    /// Indexes the tree of `root`.
    #[must_use]
    pub fn new(root: &'a SyntaxNode) -> Self {
        let leaves = tokens(root);
        let mut index_by_offset = HashMap::new();
        for (index, leaf) in leaves.iter().enumerate() {
            if !text_of(leaf).is_empty() {
                index_by_offset
                    .entry(leaf.span.start_offset())
                    .or_insert(index);
            }
        }
        let mut starts = HashSet::new();
        collect_starts(root, &mut starts);
        Self {
            leaves,
            index_by_offset,
            starts,
        }
    }

    /// The KDoc comments of the tree, in source order.
    #[must_use]
    pub fn kdocs(&self) -> Vec<&'a SyntaxNode> {
        self.leaves.iter().copied().filter(|l| is_kdoc(l)).collect()
    }

    /// The KDoc comment that directly precedes `declaration`, if there is one.
    #[must_use]
    pub fn documenting(&self, declaration: &SyntaxNode) -> Option<&'a SyntaxNode> {
        let index = *self.index_by_offset.get(&declaration.span.start_offset())?;
        self.leaves[..index]
            .iter()
            .rev()
            .find(|leaf| !is_blank(leaf))
            .copied()
            .filter(|leaf| is_kdoc(leaf))
    }

    /// Whether the token after `comment` starts a declaration or a file header.
    #[must_use]
    pub fn precedes_declaration(&self, comment: &SyntaxNode) -> bool {
        let Some(&index) = self.index_by_offset.get(&comment.span.start_offset()) else {
            return false;
        };
        self.leaves[index + 1..]
            .iter()
            .find(|leaf| !is_blank(leaf) && !is_comment(leaf))
            .is_some_and(|leaf| {
                self.starts.contains(&leaf.span.start_offset())
                    || KEYWORDS_BEFORE_DECLARATIONS.contains(&text_of(leaf))
            })
    }
}

fn collect_starts(node: &SyntaxNode, starts: &mut HashSet<usize>) {
    if STARTS.contains(&node.kind.as_str()) && !node.children.is_empty() {
        starts.insert(node.span.start_offset());
    }
    node.children.iter().for_each(|c| collect_starts(c, starts));
}

fn is_blank(leaf: &SyntaxNode) -> bool {
    let text = text_of(leaf);
    text.trim().is_empty() || text == ";"
}

/// The kinds in `kinds` as an owned set, for a check's `node_kinds`.
#[must_use]
pub fn kind_set(kinds: &[&str]) -> BTreeSet<String> {
    kinds.iter().map(|k| (*k).to_owned()).collect()
}
