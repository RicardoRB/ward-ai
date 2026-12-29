//! A file that two crates hold, such as a module that two test targets share, declares each of its
//! items once in each of them (#1359). A use found in one crate is not a use of the other crate's
//! item, so a question about who uses an item asks every copy.
use ra_ap_hir::{self as hir, Semantics};
use ra_ap_ide_db::{RootDatabase, defs::Definition};
use ra_ap_syntax::{AstNode, SyntaxNode, ast, ast::HasName};
use ra_ap_vfs::FileId;

/// The list of associated items and the `impl` or trait that has it.
const HOLDERS_OF_ASSOCIATED: usize = 2;

/// `definition`, declared by `node` of `file`, and the same item of each other module that the file
/// is. The items of a module and of its `impl`s and traits are matched: one in a function body
/// stands alone.
pub(super) fn of<'db>(sema: &Semantics<'db, RootDatabase>, definition: Definition<'db>, file: FileId, node: &SyntaxNode) -> Vec<Definition<'db>> {
    let db = sema.db;
    let mut found = vec![definition];
    let modules: Vec<_> = sema.file_to_module_defs(file).collect();
    let associated = node.parent().is_some_and(|parent| ast::AssocItemList::can_cast(parent.kind()));
    // The item itself and, around an associated one, its list and the `impl` or trait.
    let holders = 1 + usize::from(associated) * HOLDERS_OF_ASSOCIATED;
    let module_item = node.ancestors().skip(holders).all(|up| ast::Module::can_cast(up.kind()) || ast::ItemList::can_cast(up.kind()) || ast::SourceFile::can_cast(up.kind()));
    if modules.len() < 2 || !module_item {
        return found;
    }
    // The inline modules around the item, outermost first.
    let mut inline: Vec<String> = node.ancestors().skip(1).filter_map(ast::Module::cast).filter_map(|module| Some(module.name()?.text().to_string())).collect();
    inline.reverse();
    for root in modules {
        let module = inline.iter().try_fold(root, |module, name| module.children(db).find(|child| child.name(db).is_some_and(|own| own.as_str() == name)));
        let Some(module) = module else { continue };
        let copies = if associated { functions_at(sema, module, file, node) } else { items_like(db, module, &definition) };
        for copy in copies {
            if !found.contains(&copy) {
                found.push(copy);
            }
        }
    }
    found
}

/// The items of `module` of the kind and name of `definition`.
fn items_like<'db>(db: &'db RootDatabase, module: hir::Module, definition: &Definition<'db>) -> Vec<Definition<'db>> {
    let same = |other: &Definition<'db>| std::mem::discriminant(other) == std::mem::discriminant(definition) && other.name(db) == definition.name(db);
    module.declarations(db).into_iter().map(Definition::from).filter(same).collect()
}

/// The functions of the `impl`s and traits of `module` that `node` of `file` declares.
fn functions_at<'db>(sema: &Semantics<'db, RootDatabase>, module: hir::Module, file: FileId, node: &SyntaxNode) -> Vec<Definition<'db>> {
    let db = sema.db;
    let of_impls = module.impl_defs(db).into_iter().flat_map(|block| block.items(db));
    let of_traits = module.declarations(db).into_iter().filter_map(|declared| match declared {
        hir::ModuleDef::Trait(declared) => Some(declared.items(db)),
        _ => None,
    });
    let declared_here = |function: &hir::Function| {
        sema.source(*function).is_some_and(|source| source.file_id.original_file(db).file_id(db) == file && source.value.syntax().text_range() == node.text_range())
    };
    let functions = of_impls.chain(of_traits.flatten()).filter_map(|item| match item {
        hir::AssocItem::Function(function) => Some(function),
        _ => None,
    });
    functions.filter(declared_here).map(Definition::Function).collect()
}
