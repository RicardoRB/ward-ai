//! Whether a function is used only where it is called: a function pointer taken anywhere fixes its
//! signature. A plain call never does, so the syntax of the files that spell the name answers for
//! those, and the analyzer's search, which infers every body it looks into, is asked only about the
//! mentions that are not plainly calls.
//!
//! It also answers whether every call of a function awaits what it returns on the spot.
use crate::infrastructure::facts::copies;
use crate::infrastructure::facts::large::Unread;
use crate::infrastructure::facts::surface::is_awaited;
use crate::infrastructure::facts::usage::captured_names;
use ra_ap_hir::{self as hir, AsAssocItem as _, AssocItemContainer, EditionedFileId, Semantics};
use ra_ap_ide_db::{
    RootDatabase,
    base_db::SourceDatabase,
    defs::Definition,
    search::{FileReferenceNode, SearchScope, UsageSearchResult},
};
use ra_ap_syntax::{AstNode, SyntaxKind, SyntaxNode, SyntaxToken, TextRange, ast};
use ra_ap_vfs::FileId;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

/// The longest name the analyzer searches for by the path of its type instead of by its uses, when
/// it is told no place to look.
const SHORT_NAME: usize = 7;

/// Where a file mentions a name other than as a call, and whether the mention can be part of a path.
type Mentions = HashMap<String, Vec<(TextRange, bool)>>;

/// The mentions of the files of the project, each file read once however many functions ask.
pub(super) struct Pointers<'a> {
    /// The files that spell a name.
    spelling: &'a dyn Fn(&str) -> Vec<FileId>,
    read: RefCell<HashMap<EditionedFileId, Rc<Mentions>>>,
    /// The bodies where a pointer could be taken unseen, and the file asked about.
    unread: (&'a Unread<'a>, FileId),
}

impl<'a> Pointers<'a> {
    pub(super) fn new(spelling: &'a dyn Fn(&str) -> Vec<FileId>, unread: (&'a Unread<'a>, FileId)) -> Pointers<'a> {
        Pointers { spelling, read: RefCell::new(HashMap::new()), unread }
    }

    /// Whether a body of one of the files that spell `name`, one the facts must not rely on,
    /// mentions it.
    fn unseen(&self, db: &RootDatabase, declared: hir::Function, name: &str) -> bool {
        let files: Vec<FileId> = self.files(db, declared, name).into_iter().map(|file| file.file_id(db)).collect();
        let (unread, asked) = self.unread;
        unread.mentioned(asked, &files, name)
    }

    /// Whether every use of `declared` in the project is a call, as the analyzer's search for its
    /// uses answers it.
    pub(super) fn only_calls(&self, sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, declared: hir::Function) -> bool {
        let name = declared.name(db).as_str().to_owned();
        if self.unseen(db, declared, &name) {
            return false;
        }
        let found = self.not_called(db, declared, &name);
        // For such a name only the mentions that can be part of a path count, as for the analyzer's
        // own search for it. That search is not asked: told no place to look, it follows the type of
        // a public `impl` into every crate that depends on this one, tests and benches among them.
        let paths_only = name.len() <= SHORT_NAME && is_inherent_without_self(db, declared);
        let definitions = copies_of(sema, declared);
        found.into_iter().filter(|(_, _, path)| *path || !paths_only).all(|(file_id, range, _)| {
            let scope = SearchScope::file_range(hir::FileRange { file_id, range });
            definitions.iter().all(|definition| calls(&definition.usages(sema).in_scope(&scope).all()))
        })
    }

    /// Whether every call of `declared` in the project awaits what it returns right there, so that
    /// nothing keeps that value. A mention in the tokens of a macro may keep it.
    pub(super) fn only_awaited(&self, sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, declared: hir::Function) -> bool {
        let name = declared.name(db).as_str().to_owned();
        if self.unseen(db, declared, &name) {
            return false;
        }
        let definitions = copies_of(sema, declared);
        self.files(db, declared, &name).into_iter().all(|file| {
            let text = db.file_text(file.file_id(db)).text(db).clone();
            let held = not_awaited(ast::SourceFile::parse(&text, file.edition(db)).tree().syntax(), &name);
            held.into_iter().all(|range| {
                let scope = SearchScope::file_range(hir::FileRange { file_id: file, range });
                definitions.iter().all(|definition| definition.usages(sema).in_scope(&scope).all().iter().next().is_none())
            })
        })
    }

    /// The files that spell `name` in the source root of the crate of `declared`, which is all the
    /// analyzer searches for a function that is not `pub`; no other function is asked about.
    fn files(&self, db: &RootDatabase, declared: hir::Function, name: &str) -> Vec<EditionedFileId> {
        let spelled: BTreeSet<FileId> = [name.to_owned(), format!("r#{name}")].iter().flat_map(|written| (self.spelling)(written)).collect();
        let krate = declared.module(db).krate(db);
        let root = db.file_source_root(krate.root_file(db)).source_root_id(db);
        let own = spelled.into_iter().filter(|file| db.file_source_root(*file).source_root_id(db) == root);
        own.map(|file| EditionedFileId::new(db, file, krate.edition(db))).collect()
    }

    /// The mentions of `name` that are not plainly calls.
    fn not_called(&self, db: &RootDatabase, declared: hir::Function, name: &str) -> Vec<(EditionedFileId, TextRange, bool)> {
        let mut found = Vec::new();
        for file in self.files(db, declared, name) {
            if let Some(mentions) = self.mentions(db, file).get(name) {
                found.extend(mentions.iter().map(|(range, path)| (file, *range, *path)));
            }
        }
        found
    }

    fn mentions(&self, db: &RootDatabase, file: EditionedFileId) -> Rc<Mentions> {
        let read = || {
            let text = db.file_text(file.file_id(db)).text(db).clone();
            Rc::new(mentions_of(ast::SourceFile::parse(&text, file.edition(db)).tree().syntax()))
        };
        self.read.borrow_mut().entry(file).or_insert_with(read).clone()
    }
}

/// The function as each crate that holds its file knows it, so a pointer taken in any of them counts.
fn copies_of<'db>(sema: &Semantics<'db, RootDatabase>, declared: hir::Function) -> Vec<Definition<'db>> {
    let definition = Definition::Function(declared);
    let Some(source) = sema.source(declared) else { return vec![definition] };
    let file = source.file_id.original_file(sema.db).file_id(sema.db);
    copies::of(sema, definition, file, source.value.syntax())
}

/// Whether the function is used by the path of its type only: an associated function of an
/// inherent implementation that takes no `self`.
fn is_inherent_without_self(db: &RootDatabase, declared: hir::Function) -> bool {
    let inherent = match declared.as_assoc_item(db).map(|item| item.container(db)) {
        Some(AssocItemContainer::Impl(block)) => block.trait_(db).is_none() && block.self_ty(db).as_adt().is_some(),
        _ => false,
    };
    inherent && !declared.has_self_param(db)
}

fn calls(found: &UsageSearchResult) -> bool {
    found.iter().all(|(_, references)| references.iter().all(|reference| match &reference.name {
        FileReferenceNode::NameRef(name) => called(name),
        _ => false,
    }))
}

/// Whether a name is the method of a call or the callee of a call.
fn called(name: &ast::NameRef) -> bool {
    let method = name.syntax().parent().and_then(ast::MethodCallExpr::cast).is_some();
    let path = name.syntax().ancestors().find_map(ast::PathExpr::cast);
    let callee = path.and_then(|path| ast::CallExpr::cast(path.syntax().parent()?).filter(|call| call.expr().is_some_and(|callee| callee.syntax() == path.syntax())));
    method || callee.is_some()
}

/// The tokens below `root` spelled `name` that neither declare it nor call it with an `.await`.
fn not_awaited(root: &SyntaxNode, name: &str) -> Vec<TextRange> {
    let spelled = root.descendants_with_tokens().filter_map(|element| element.into_token()).filter(|token| token.kind() == SyntaxKind::IDENT && token.text().trim_start_matches("r#") == name);
    let used = spelled.filter(|token| !token.parent().is_some_and(|parent| ast::Name::can_cast(parent.kind())));
    used.filter(|token| !is_awaited(token)).map(|token| token.text_range()).collect()
}

/// Every mention below `root` that is not plainly a call: the tokens of macro calls, the names that
/// format strings capture there, and every other reference that is not the callee of a call.
fn mentions_of(root: &SyntaxNode) -> Mentions {
    let mut found = Mentions::new();
    for token in root.descendants_with_tokens().filter_map(|element| element.into_token()) {
        let in_tree = token.parent().is_some_and(|parent| parent.kind() == SyntaxKind::TOKEN_TREE);
        match token.kind() {
            SyntaxKind::IDENT => {
                if let Some(path) = not_a_call(&token) {
                    found.entry(token.text().trim_start_matches("r#").to_owned()).or_default().push((token.text_range(), path));
                }
            }
            SyntaxKind::STRING if in_tree => {
                for name in captured_names(token.text()) {
                    found.entry(name).or_default().push((token.text_range(), false));
                }
            }
            _ => {}
        }
    }
    found
}

/// None for a token that declares a name or calls it; else whether it can be part of a path.
fn not_a_call(token: &SyntaxToken) -> Option<bool> {
    let parent = token.parent()?;
    if parent.kind() == SyntaxKind::TOKEN_TREE {
        return Some(true);
    }
    if ast::Name::can_cast(parent.kind()) {
        return None;
    }
    let Some(name) = ast::NameRef::cast(parent) else { return Some(true) };
    (!called(&name)).then(|| name.syntax().parent().is_some_and(|up| ast::PathSegment::can_cast(up.kind())))
}
