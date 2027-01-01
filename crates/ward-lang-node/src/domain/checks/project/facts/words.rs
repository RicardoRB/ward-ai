//! The words and strings a file writes besides its identifiers, and whether its exports can be
//! read from names at all: what `no-unresolved-imports` asks of an imported file.

use crate::domain::project::tokens::{IDENTIFIER, STRING, Tokens, signed, unquote};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;

const OPAQUE_TAGS: [&str; 2] = ["@typedef", "@callback"];
/// A longer text is kept as its digest.
const LONGEST_WORD: usize = 64;
/// The offset basis and the prime of 128-bit FNV-1a.
const BASIS: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
const PRIME: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;

/// The texts of the tokens that are no identifier, and of the string literals without quotes. A
/// text that reads as a word is kept as it is; punctuation and other strings are kept as a short
/// digest, so the summary of a file does not hold its long strings.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Words {
    /// The texts that are short words.
    pub texts: BTreeSet<String>,
    /// The digests of the others.
    pub digests: BTreeSet<String>,
}

impl Words {
    pub(super) fn read(tree: &SyntaxNode, identifiers: &BTreeMap<String, usize>) -> Self {
        let tokens = Tokens::of(tree);
        let mut words = Self::default();
        let mut seen = BTreeSet::new();
        for i in 0..signed(tokens.len()) {
            // a keyword such as `infer` or `type` can be an exported name, so any token counts
            let text = if tokens.kind(i) == STRING { unquote(tokens.text(i)) } else { tokens.text(i).to_owned() };
            if !identifiers.contains_key(&text) && seen.insert(text.clone()) {
                words.keep(text);
            }
        }
        words
    }

    fn keep(&mut self, text: String) {
        if is_word(&text) {
            self.texts.insert(text);
        } else {
            self.digests.insert(digest_of(&text));
        }
    }

    /// Whether `name` is one of the texts.
    #[must_use]
    pub fn holds(&self, name: &str) -> bool {
        if is_word(name) {
            self.texts.contains(name)
        } else {
            self.digests.contains(&digest_of(name))
        }
    }
}

fn is_word(text: &str) -> bool {
    !text.is_empty() && text.len() <= LONGEST_WORD && text.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$')
}

/// The 128-bit FNV-1a hash of `text`, in hexadecimal.
fn digest_of(text: &str) -> String {
    let hash = text.bytes().fold(BASIS, |hash, byte| (hash ^ u128::from(byte)).wrapping_mul(PRIME));
    format!("{hash:032x}")
}

/// Whether the file's exports cannot be read from its names alone: it uses CommonJS (`module` or
/// `exports`), writes `export =`, or documents a type that TypeScript importers see.
pub(super) fn is_opaque(tree: &SyntaxNode) -> bool {
    let tokens = Tokens::of(tree);
    let commonjs = (0..signed(tokens.len()))
        .any(|i| tokens.kind(i) == IDENTIFIER && matches!(tokens.text(i), "module" | "exports"));
    let assigned = (0..signed(tokens.len())).any(|i| tokens.is_keyword(i, "export") && tokens.text(i + 1) == "=");
    commonjs || assigned || documents_types(tree)
}

fn documents_types(node: &SyntaxNode) -> bool {
    (node.kind == "comment"
        && node.fields.get("text").is_some_and(|text| OPAQUE_TAGS.iter().any(|tag| text.contains(tag))))
        || node.children.iter().any(documents_types)
}
