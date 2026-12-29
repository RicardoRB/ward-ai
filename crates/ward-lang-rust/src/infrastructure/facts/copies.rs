//! A file that two crates hold, such as a module that two test targets share, declares each of its
//! items once in each of them (#1359). A use found in one crate is not a use of the other crate's
//! item, so a question about who uses an item asks every copy.
use ra_ap_hir::Semantics;
use ra_ap_ide_db::{RootDatabase, defs::Definition};
use ra_ap_syntax::{AstNode, SyntaxNode, ast, ast::HasName};
use ra_ap_vfs::FileId;

/// `definition`, declared by `node` of `file`, and the same item of each other module that the file
/// is. Only the items of a module are matched: one in a function body or an `impl` stands alone.
pub(super) fn of<'db>(sema: &Semantics<'db, RootDatabase>, definition: Definition<'db>, file: FileId, node: &SyntaxNode) -> Vec<Definition<'db>> {
    let db = sema.db;
    let mut found = vec![definition];
    let modules: Vec<_> = sema.file_to_module_defs(file).collect();
    let module_item = node.ancestors().skip(1).all(|up| ast::Module::can_cast(up.kind()) || ast::ItemList::can_cast(up.kind()) || ast::SourceFile::can_cast(up.kind()));
    if modules.len() < 2 || !module_item {
        return found;
    }
    // The inline modules around the item, outermost first.
    let mut inline: Vec<String> = node.ancestors().skip(1).filter_map(ast::Module::cast).filter_map(|module| Some(module.name()?.text().to_string())).collect();
    inline.reverse();
    for root in modules {
        let module = inline.iter().try_fold(root, |module, name| module.children(db).find(|child| child.name(db).is_some_and(|own| own.as_str() == name)));
        let same = |other: &Definition<'db>| std::mem::discriminant(other) == std::mem::discriminant(&definition) && other.name(db) == definition.name(db);
        let copies = module.into_iter().flat_map(|module| module.declarations(db)).map(Definition::from).filter(same);
        for copy in copies {
            if !found.contains(&copy) {
                found.push(copy);
            }
        }
    }
    found
}
