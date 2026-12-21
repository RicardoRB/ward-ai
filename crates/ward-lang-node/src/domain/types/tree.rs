//! Reading the syntax tree for the type facts, as 0.12.x `TreeKit`, `TreeText` and `TokenCursor`
//! do: the parts of a node leave its comments and error nodes out.

use super::model::TsType;
use ward_analysis_api::domain::ir::SyntaxNode;

const COMMENT: &str = "comment";
const ERROR: &str = "error";
const TEXT: &str = "text";

/// The children of `node` that are neither comments nor error nodes.
pub fn parts(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    node.children.iter().filter(|child| child.kind != COMMENT && child.kind != ERROR).collect()
}

/// The first part of `node` of `kind`.
pub fn child<'t>(node: &'t SyntaxNode, kind: &str) -> Option<&'t SyntaxNode> {
    node.children.iter().find(|part| part.kind == kind && part.kind != COMMENT && part.kind != ERROR)
}

/// Every part of `node` of `kind`.
pub fn children<'t>(node: &'t SyntaxNode, kind: &str) -> Vec<&'t SyntaxNode> {
    node.children.iter().filter(|part| part.kind == kind && part.kind != COMMENT && part.kind != ERROR).collect()
}

/// The first node of `kind` below `node`, depth first.
pub fn find<'t>(node: &'t SyntaxNode, kind: &str) -> Option<&'t SyntaxNode> {
    for part in parts(node) {
        if part.kind == kind {
            return Some(part);
        }
        if let Some(deeper) = find(part, kind) {
            return Some(deeper);
        }
    }
    None
}

/// Every outermost node of `kind` below `node`.
pub fn find_all<'t>(node: &'t SyntaxNode, kind: &str) -> Vec<&'t SyntaxNode> {
    let mut found = Vec::new();
    for part in parts(node) {
        if part.kind == kind {
            found.push(part);
        } else {
            found.extend(find_all(part, kind));
        }
    }
    found
}

fn token_text(node: &SyntaxNode) -> Option<&str> {
    node.fields.get(TEXT).map(String::as_str)
}

/// Whether `node` has the token `token` as a part, or as the only token of a part that is not an
/// identifier.
pub fn has_token(node: &SyntaxNode, token: &str) -> bool {
    parts(node).iter().any(|part| {
        (part.children.is_empty() && token_text(part) == Some(token))
            || (part.children.len() == 1 && part.children[0].children.is_empty() && token_text(&part.children[0]) == Some(token) && part.kind != "identifier")
    })
}

/// The tokens under `node`, comments and error nodes left out.
pub fn leaves(node: &SyntaxNode) -> Vec<String> {
    let mut out = Vec::new();
    collect(node, &mut out);
    out
}

fn collect(node: &SyntaxNode, out: &mut Vec<String>) {
    if node.kind == COMMENT || node.kind == ERROR {
        return;
    }
    if node.children.is_empty() {
        out.push(token_text(node).unwrap_or("").to_owned());
        return;
    }
    for child in &node.children {
        collect(child, out);
    }
}

/// The tokens of `node` joined.
pub fn text(node: &SyntaxNode) -> String {
    leaves(node).concat()
}

/// The text of `node`, empty when there is none.
pub fn text_of(node: Option<&SyntaxNode>) -> String {
    node.map(text).unwrap_or_default()
}
/// The identifier a variable declaration names.
pub fn variable_name(declaration: &SyntaxNode) -> Option<&SyntaxNode> {
    let name = child(declaration, "identifierOrKeyWord").or_else(|| child(declaration, "assignable"))?;
    if name.kind == "identifier" { Some(name) } else { find(name, "identifier") }
}

/// `literal` without the quotes around it.
pub fn unquote(literal: &str) -> String {
    let bytes = literal.as_bytes();
    let quoted = bytes.len() >= 2 && matches!(bytes[0], b'"' | b'\'' | b'`') && bytes[bytes.len() - 1] == bytes[0];
    if quoted { literal[1..literal.len() - 1].to_owned() } else { literal.to_owned() }
}

/// Whether `token` is one character that is neither a letter, a digit, `_` nor `$`.
pub fn is_punctuation(token: &str) -> bool {
    let mut chars = token.chars();
    match (chars.next(), chars.next()) {
        (Some(first), None) => !first.is_alphanumeric() && first != '_' && first != '$',
        _ => false,
    }
}

/// A position in a list of tokens, which fails rather than throws.
pub struct TokenCursor {
    tokens: Vec<String>,
    position: usize,
    failed: bool,
}

impl TokenCursor {
    pub fn new(tokens: Vec<String>) -> Self {
        Self { tokens, position: 0, failed: false }
    }

    pub fn accept(&mut self, token: &str) -> bool {
        let found = self.at(token);
        if found {
            self.position += 1;
        }
        found
    }

    // Named require, not expect: expect-used cannot see from another file that this is not Option::expect until Rust type facts land (#1248).
    pub fn require(&mut self, token: &str) {
        if !self.accept(token) {
            self.failed = true;
        }
    }

    pub fn take(&mut self) -> String {
        let token = self.peek(0).to_owned();
        self.position += 1;
        token
    }

    pub fn skip(&mut self, count: usize) {
        self.position += count;
    }

    pub fn fail(&mut self) -> TsType {
        self.failed = true;
        TsType::Unknown
    }

    pub const fn has_failed(&self) -> bool {
        self.failed
    }
}

/// Looking ahead.
impl TokenCursor {
    pub fn peek(&self, ahead: usize) -> &str {
        self.tokens.get(self.position + ahead).map_or("", String::as_str)
    }

    pub fn at(&self, token: &str) -> bool {
        self.peek(0) == token
    }

    pub fn is_finished(&self) -> bool {
        self.position == self.tokens.len()
    }

    pub fn is_open(&self) -> bool {
        self.position < self.tokens.len()
    }

    /// Whether the parenthesis at the cursor closes before `=>`.
    pub fn is_function_ahead(&self) -> bool {
        let mut depth: i64 = 0;
        for index in self.position..self.tokens.len() {
            depth += i64::from(self.tokens[index] == "(");
            depth -= i64::from(self.tokens[index] == ")");
            if depth == 0 {
                return index + 1 < self.tokens.len() && self.tokens[index + 1] == "=>";
            }
        }
        false
    }
}
