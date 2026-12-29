//! How the left-out bodies of a file write each name: what a name resolves to there follows from
//! it, so two texts that give every name the same ways resolve every name alike (#1406).
//!
//! A way is one mention: the path it is part of, what holds it, whether it is a call and whether
//! that call is awaited, whether a binding of the name is in scope, and the scopes around it that say what names mean there (their
//! `use`s, local items, generic parameters, `else` branches and statement macros). The ways of a
//! name are a set, so a mention written as another one already is changes nothing.
use super::surface::{Fnv, is_awaited, is_called, is_comment};
use ra_ap_syntax::{AstNode, SyntaxKind, SyntaxNode, SyntaxToken, ast, ast::HasGenericParams, ast::HasLoopBody as _, ast::HasName as _};
use std::collections::{BTreeMap, BTreeSet};

/// The macros of the standard library that a statement may call: none brings a name into scope.
const STD_STATEMENT_MACROS: [&str; 14] = ["assert", "assert_eq", "assert_ne", "debug_assert", "debug_assert_eq", "debug_assert_ne", "eprint", "eprintln", "panic", "print", "println", "todo", "unimplemented", "unreachable"];

/// One scope around the walk.
#[derive(Default)]
struct Scope {
    /// The digest of what this scope and those around it say about names.
    chain: u64,
    /// The names bound here so far.
    bound: BTreeSet<String>,
    /// Whether this is an item, which sees no binding of the scopes around it.
    item: bool,
}

#[derive(Default)]
pub(super) struct Written {
    scopes: Vec<Scope>,
    ways: BTreeMap<String, BTreeSet<u64>>,
}

impl Written {
    pub(super) fn enter(&mut self, node: &SyntaxNode) {
        if !opens_scope(node) {
            return;
        }
        let around = self.scopes.last().map_or(0, |scope| scope.chain);
        let chain = match marker(node) {
            Some(marker) => {
                let mut hash = Fnv::default();
                hash.number(around);
                hash.number(marker);
                hash.value()
            }
            None => around,
        };
        self.scopes.push(Scope { chain, bound: BTreeSet::new(), item: is_item(node.kind()) });
        // the pattern of a `for` binds in the body of the loop and not in what it walks
        if let Some(pattern) = node.parent().and_then(ast::ForExpr::cast).filter(|each| each.loop_body().is_some_and(|body| body.syntax() == node)).and_then(|each| each.pat()) {
            self.bind(&pattern);
        }
    }

    /// A binding is in scope from the end of what declares it, so the value of a `let` still reads
    /// the name from outside.
    pub(super) fn leave(&mut self, node: &SyntaxNode) {
        if opens_scope(node) {
            self.scopes.pop();
        }
        let pattern = match node.kind() {
            SyntaxKind::LET_STMT => ast::LetStmt::cast(node.clone()).and_then(|statement| statement.pat()),
            SyntaxKind::LET_EXPR => ast::LetExpr::cast(node.clone()).and_then(|test| test.pat()),
            SyntaxKind::PARAM => ast::Param::cast(node.clone()).and_then(|parameter| parameter.pat()),
            SyntaxKind::IDENT_PAT if is_in_match_arm(node) => ast::Pat::cast(node.clone()),
            _ => None,
        };
        if let Some(pattern) = pattern {
            self.bind(&pattern);
        }
        if let Some(call) = ast::MacroCall::cast(node.clone()).filter(is_statement_macro) {
            // what it expands to may bind a name that the call gives it
            let names = call.token_tree().into_iter().flat_map(|tree| tree.syntax().descendants_with_tokens().filter_map(|part| part.into_token()));
            let names: Vec<String> = names.filter(|token| token.kind() == SyntaxKind::IDENT).map(|token| token.text().to_owned()).collect();
            if let Some(scope) = self.scopes.last_mut() {
                scope.bound.extend(names);
            }
        }
    }

    fn bind(&mut self, pattern: &ast::Pat) {
        let names = pattern.syntax().descendants().filter_map(ast::IdentPat::cast).filter_map(|binding| binding.name());
        if let Some(scope) = self.scopes.last_mut() {
            scope.bound.extend(names.map(|name| name.text().to_string()));
        }
    }

    /// An identifier of a left-out body.
    pub(super) fn identifier(&mut self, token: &SyntaxToken) {
        let mut hash = Fnv::default();
        match token.parent() {
            Some(holder) if holder.kind() == SyntaxKind::TOKEN_TREE => in_macro(&mut hash, &holder, token),
            Some(holder) => in_tree(&mut hash, &holder, token),
            None => {}
        }
        self.record(token.text(), hash);
    }

    /// A name that a format string of a left-out body captures.
    pub(super) fn capture(&mut self, name: &str) {
        let mut hash = Fnv::default();
        hash.feed("capture");
        self.record(name, hash);
    }

    fn record(&mut self, name: &str, mut way: Fnv) {
        way.number(self.scopes.last().map_or(0, |scope| scope.chain));
        way.byte(u8::from(self.is_bound(name)));
        self.ways.entry(name.to_owned()).or_default().insert(way.value());
    }

    fn is_bound(&self, name: &str) -> bool {
        for scope in self.scopes.iter().rev() {
            if scope.bound.contains(name) {
                return true;
            }
            if scope.item {
                break;
            }
        }
        false
    }

    /// One digest of the ways of each name.
    pub(super) fn finish(self) -> BTreeMap<String, u64> {
        let digest = |ways: BTreeSet<u64>| {
            let mut hash = Fnv::default();
            ways.into_iter().for_each(|way| hash.number(way));
            hash.value()
        };
        self.ways.into_iter().map(|(name, ways)| (name, digest(ways))).collect()
    }
}

/// A mention inside the tokens of a macro, which are not parsed: the macro, the path written in
/// front of the name and whether it is called.
fn in_macro(hash: &mut Fnv, tree: &SyntaxNode, token: &SyntaxToken) {
    hash.feed("macro");
    if let Some(path) = tree.ancestors().find_map(ast::MacroCall::cast).and_then(|call| call.path()) {
        feed_tokens(hash, path.syntax());
    }
    let before = std::iter::successors(token.prev_token(), SyntaxToken::prev_token).filter(|token| !is_comment(token.kind()));
    for part in before {
        if !matches!(part.kind(), SyntaxKind::COLON | SyntaxKind::COLON2 | SyntaxKind::IDENT | SyntaxKind::CRATE_KW | SyntaxKind::SELF_KW | SyntaxKind::SUPER_KW | SyntaxKind::DOT) {
            break;
        }
        hash.feed(part.text());
    }
    hash.byte(u8::from(is_called(token)));
}

/// A mention in the syntax tree. A method or a field is what its receiver's type says and no fact
/// reads which, so such mentions differ only in whether they are awaited calls, which the notes of
/// an `async fn` read.
fn in_tree(hash: &mut Fnv, holder: &SyntaxNode, token: &SyntaxToken) {
    let Some(user) = holder.parent() else { return };
    if matches!(user.kind(), SyntaxKind::METHOD_CALL_EXPR | SyntaxKind::FIELD_EXPR) {
        hash.feed("member");
        hash.byte(u8::from(is_awaited(token)));
        return;
    }
    hash.number(u64::from(u16::from(holder.kind())));
    hash.number(u64::from(u16::from(user.kind())));
    if user.kind() == SyntaxKind::PATH_SEGMENT {
        let path = user.ancestors().take_while(|up| matches!(up.kind(), SyntaxKind::PATH | SyntaxKind::PATH_SEGMENT)).last();
        if let Some(path) = path {
            feed_tokens(hash, &path);
            holds(hash, &path);
        }
    }
    hash.byte(u8::from(is_called(token)));
    hash.byte(u8::from(is_awaited(token)));
}

/// What holds a path: a path that is the value of a field without a name of its own is read as
/// another thing than one that follows a `:`.
fn holds(hash: &mut Fnv, path: &SyntaxNode) {
    let held = path.parent();
    let field = held.as_ref().and_then(SyntaxNode::parent);
    held.iter().chain(field.iter()).for_each(|up| hash.number(u64::from(u16::from(up.kind()))));
    let named = field.and_then(ast::RecordExprField::cast).is_some_and(|field| field.colon_token().is_some());
    hash.byte(u8::from(named));
}

fn feed_tokens(hash: &mut Fnv, node: &SyntaxNode) {
    node.descendants_with_tokens().filter_map(|part| part.into_token()).filter(|token| !is_comment(token.kind())).for_each(|token| hash.feed(token.text()));
}

fn opens_scope(node: &SyntaxNode) -> bool {
    use SyntaxKind::{BLOCK_EXPR, CLOSURE_EXPR, FOR_EXPR, IF_EXPR, MATCH_ARM, WHILE_EXPR};
    is_item(node.kind()) || matches!(node.kind(), BLOCK_EXPR | CLOSURE_EXPR | FOR_EXPR | IF_EXPR | MATCH_ARM | WHILE_EXPR) || conditions(node).next().is_some()
}

/// The attributes of `node` that say which builds hold it: whether a mention is in test code is
/// part of how it writes its name (#1359).
fn conditions(node: &SyntaxNode) -> impl Iterator<Item = ast::Attr> {
    let said = |attribute: &ast::Attr| {
        let names_tests = || attribute.path().and_then(|path| path.segment()?.name_ref()).is_some_and(|name| name.text() == "test" || name.text() == "bench");
        matches!(attribute.meta(), Some(ast::Meta::CfgMeta(_) | ast::Meta::CfgAttrMeta(_))) || names_tests()
    };
    node.children().filter_map(ast::Attr::cast).filter(said)
}

fn is_item(kind: SyntaxKind) -> bool {
    use SyntaxKind::{CONST, FN, IMPL, MODULE, STATIC, TRAIT};
    matches!(kind, CONST | FN | IMPL | MODULE | STATIC | TRAIT)
}

fn is_in_match_arm(node: &SyntaxNode) -> bool {
    use SyntaxKind::{FOR_EXPR, LET_EXPR, LET_STMT, MATCH_ARM, PARAM};
    node.ancestors().find(|up| matches!(up.kind(), FOR_EXPR | LET_EXPR | LET_STMT | MATCH_ARM | PARAM)).is_some_and(|up| up.kind() == MATCH_ARM)
}

/// Whether the call is a statement of a block and may bring names into it.
fn is_statement_macro(call: &ast::MacroCall) -> bool {
    let holder = call.syntax().parent();
    let holder = holder.as_ref().and_then(|parent| if parent.kind() == SyntaxKind::MACRO_EXPR { parent.parent() } else { Some(parent.clone()) });
    let statement = holder.is_some_and(|holder| matches!(holder.kind(), SyntaxKind::EXPR_STMT | SyntaxKind::STMT_LIST));
    statement && !call.path().is_some_and(|path| STD_STATEMENT_MACROS.contains(&path.syntax().text().to_string().as_str()))
}

/// The digest of what a scope says about the names written in it, or none when it says nothing.
fn marker(node: &SyntaxNode) -> Option<u64> {
    let mut hash = Fnv::default();
    let empty = hash.value();
    if is_else_branch(node) {
        hash.feed("else");
    }
    conditions(node).for_each(|attribute| feed_tokens(&mut hash, attribute.syntax()));
    match node.kind() {
        SyntaxKind::BLOCK_EXPR => ast::BlockExpr::cast(node.clone()).and_then(|block| block.stmt_list()).into_iter().for_each(|list| list.syntax().children().for_each(|child| statement(&mut hash, &child))),
        SyntaxKind::FN => ast::Fn::cast(node.clone()).into_iter().for_each(|function| generics(&mut hash, &function)),
        SyntaxKind::TRAIT => ast::Trait::cast(node.clone()).into_iter().for_each(|owner| {
            feed_name(&mut hash, owner.name());
            generics(&mut hash, &owner);
        }),
        SyntaxKind::IMPL => ast::Impl::cast(node.clone()).into_iter().for_each(|owner| {
            generics(&mut hash, &owner);
            owner.syntax().children().filter(|child| ast::Type::can_cast(child.kind())).for_each(|named| feed_tokens(&mut hash, &named));
        }),
        SyntaxKind::MODULE => ast::Module::cast(node.clone()).into_iter().for_each(|module| feed_name(&mut hash, module.name())),
        _ => {}
    }
    (hash.value() != empty).then(|| hash.value())
}

fn is_else_branch(node: &SyntaxNode) -> bool {
    let Some(parent) = node.parent() else { return false };
    let after_if = ast::IfExpr::cast(parent.clone()).is_some_and(|test| test.else_token().is_some_and(|word| word.text_range().end() <= node.text_range().start()));
    after_if || parent.kind() == SyntaxKind::LET_ELSE
}

/// What one child of a block brings into it: an item, or a macro that may expand to some.
fn statement(hash: &mut Fnv, child: &SyntaxNode) {
    if let Some(call) = called_macro(child) {
        if is_statement_macro(&call) {
            call.path().into_iter().for_each(|path| feed_tokens(hash, path.syntax()));
        }
        return;
    }
    let Some(item) = ast::Item::cast(child.clone()) else { return };
    if matches!(item, ast::Item::Use(_) | ast::Item::TypeAlias(_) | ast::Item::Module(_) | ast::Item::Enum(_) | ast::Item::MacroRules(_) | ast::Item::MacroDef(_)) {
        feed_tokens(hash, child);
    } else {
        hash.number(u64::from(u16::from(child.kind())));
        child.children().find_map(ast::Name::cast).into_iter().for_each(|name| hash.feed(name.text()));
    }
}

/// The macro call that a child of a block is: a statement or the value of the block.
fn called_macro(child: &SyntaxNode) -> Option<ast::MacroCall> {
    let value = ast::ExprStmt::cast(child.clone()).map_or_else(|| ast::Expr::cast(child.clone()), |statement| statement.expr());
    match value {
        Some(ast::Expr::MacroExpr(expression)) => expression.macro_call(),
        _ => ast::MacroCall::cast(child.clone()),
    }
}

fn generics(hash: &mut Fnv, item: &impl HasGenericParams) {
    item.generic_param_list().into_iter().for_each(|list| feed_tokens(hash, list.syntax()));
    item.where_clause().into_iter().for_each(|clause| feed_tokens(hash, clause.syntax()));
}

fn feed_name(hash: &mut Fnv, name: Option<ast::Name>) {
    name.into_iter().for_each(|name| hash.feed(name.text()));
}
