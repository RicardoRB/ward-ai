//! The read of one file, fed by the walk that reads its declarations, so that a file is walked once.
use super::tokens::{self, Found};
use super::{Body, Call, Piece, STANDARD, Texts, starts_a_coroutine};
use crate::infrastructure::facts::surface::Fnv;
use crate::infrastructure::facts::{large, queries};
use ra_ap_syntax::{AstNode, NodeOrToken, SyntaxKind, SyntaxNode, SyntaxToken, WalkEvent, ast, ast::HasName as _};
use std::collections::BTreeSet;

/// The state of the read: the bodies the walk is in, the innermost last.
#[derive(Default)]
pub(in crate::infrastructure::facts) struct Reader {
    texts: Texts,
    open: Vec<Piece>,
    /// What each body kept in `texts` mentions, until the names of the file are all known.
    mentions: Vec<BTreeSet<String>>,
}

impl Reader {
    /// What the file parsed to `tree`, which spells `spelled`, says: for a parse of its own.
    pub(in crate::infrastructure::facts) fn of(tree: &SyntaxNode, spelled: &BTreeSet<String>) -> Texts {
        let mut reader = Self::default();
        for event in tree.preorder_with_tokens() {
            match event {
                WalkEvent::Enter(NodeOrToken::Node(node)) => reader.enter(&node),
                WalkEvent::Leave(NodeOrToken::Node(node)) => reader.leave(&node),
                WalkEvent::Enter(NodeOrToken::Token(token)) => reader.token(&token),
                WalkEvent::Leave(NodeOrToken::Token(_)) => {}
            }
        }
        reader.finish(spelled)
    }

    pub(in crate::infrastructure::facts) fn enter(&mut self, node: &SyntaxNode) {
        match node.kind() {
            SyntaxKind::FN | SyntaxKind::CONST | SyntaxKind::STATIC => self.open.push(Piece::default()),
            SyntaxKind::CLOSURE_EXPR => self.add(|piece| piece.own.closures = piece.own.closures.saturating_add(1)),
            SyntaxKind::MACRO_CALL => self.macro_call(node),
            SyntaxKind::MACRO_RULES | SyntaxKind::MACRO_DEF => self.definition(node),
            SyntaxKind::USE_TREE => self.alias(node),
            _ => {}
        }
    }

    pub(in crate::infrastructure::facts) fn leave(&mut self, node: &SyntaxNode) {
        if matches!(node.kind(), SyntaxKind::FN | SyntaxKind::CONST | SyntaxKind::STATIC)
            && let Some(piece) = self.open.pop()
        {
            self.keep(node, piece);
        }
    }

    /// Keeps the body of `node`, which writes `piece`, if it can matter now or once a macro of the
    /// project takes the name of one of the standard library.
    fn keep(&mut self, node: &SyntaxNode, piece: Piece) {
        let matters = can_matter(&piece);
        if !matters && piece.calls.is_empty() {
            return;
        }
        let start = node.text_range().start().into();
        if !matters {
            self.texts.standard.push(start);
            return;
        }
        let include = if includes(&piece) {
            let mut digest = Fnv::default();
            digest.feed(&node.text().to_string());
            digest.value()
        } else {
            0
        };
        self.mentions.push(large::mentioned(node));
        self.texts.bodies.push(Body { start, include, piece, names: Vec::new() });
    }

    /// Counts a token of the innermost body. The tokens of a macro call are counted with the call.
    pub(in crate::infrastructure::facts) fn token(&mut self, token: &SyntaxToken) {
        let kind = token.kind();
        if self.open.is_empty() || kind.is_trivia() {
            return;
        }
        let Some(parent) = token.parent().filter(|parent| parent.kind() != SyntaxKind::TOKEN_TREE) else { return };
        let number = u64::from(tokens::is_untyped_integer(token));
        let operation = u64::from(parent.kind() == SyntaxKind::BIN_EXPR && kind != SyntaxKind::EQ);
        let coroutine = u64::from(starts_a_coroutine(token.text()));
        self.add(|piece| {
            piece.own.ints = piece.own.ints.saturating_add(number);
            piece.own.ops = piece.own.ops.saturating_add(operation);
            piece.own.closures = piece.own.closures.saturating_add(coroutine);
            piece.own.tokens = piece.own.tokens.saturating_add(1);
        });
    }

    /// What the file, which spells `spelled`, says.
    pub(in crate::infrastructure::facts) fn finish(mut self, spelled: &BTreeSet<String>) -> Texts {
        for (body, mentions) in self.texts.bodies.iter_mut().zip(&self.mentions) {
            // Few mentions are the parts a macro joins into names, which are matched one by one.
            let joined: BTreeSet<String> = mentions.iter().filter(|part| part.contains('*')).cloned().collect();
            let mentioned = spelled.iter().enumerate().filter(|(_, name)| {
                let name = name.trim_start_matches("r#");
                mentions.contains(name) || queries::names_one(&joined, name)
            });
            body.names = mentioned.filter_map(|(position, _)| u32::try_from(position).ok()).collect();
        }
        self.texts
    }

    fn add(&mut self, change: impl FnOnce(&mut Piece)) {
        if let Some(piece) = self.open.last_mut() {
            change(piece);
        }
    }

    fn macro_call(&mut self, node: &SyntaxNode) {
        let Some(call) = ast::MacroCall::cast(node.clone()) else { return };
        let Some(tree) = call.token_tree() else { return };
        let name = call.path().and_then(|path| path.segment()?.name_ref()).map(|name| name.text().trim_start_matches("r#").to_owned()).unwrap_or_default();
        let args = tokens::piece(tree.syntax(), &mut Found::of(&mut self.texts));
        self.add(|piece| piece.calls.push(Call { name, args }));
    }

    fn definition(&mut self, node: &SyntaxNode) {
        let Some(name) = node.children().find_map(ast::Name::cast).map(|name| name.text().trim_start_matches("r#").to_owned()) else { return };
        let trees: Vec<SyntaxNode> = node.children().filter(|child| child.kind() == SyntaxKind::TOKEN_TREE).collect();
        tokens::define(name, &trees, &mut Found::of(&mut self.texts));
    }

    fn alias(&mut self, node: &SyntaxNode) {
        let Some(tree) = ast::UseTree::cast(node.clone()) else { return };
        let Some(given) = tree.rename().and_then(|rename| rename.name()) else { return };
        let Some(named) = tree.path().and_then(|path| path.segment()?.name_ref()) else { return };
        self.texts.aliases.insert((given.text().to_string(), named.text().to_string()));
    }
}

/// Whether the expansion of the body can be too heavy: what it writes, the arguments of its calls
/// included, is too heavy, or it calls a macro that may write more than its arguments.
fn can_matter(piece: &Piece) -> bool {
    piece.written().is_over() || calls_unknown(piece)
}

/// Whether a call of `piece`, or one among its arguments, is `include!`.
fn includes(piece: &Piece) -> bool {
    piece.calls.iter().any(|call| call.name == "include" || includes(&call.args))
}

fn calls_unknown(piece: &Piece) -> bool {
    piece.calls.iter().any(|call| !STANDARD.contains(&call.name.as_str()) || calls_unknown(&call.args))
}
