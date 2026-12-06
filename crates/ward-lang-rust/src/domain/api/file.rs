//! What one Rust file declares: its types, functions, impls, modules and imports.

use super::decls::{Decls, Impl, Module, Top, Use};
use super::members::{Members, is_pub};
use super::refs::{TypeRefs, identifier, imports, variables};
use super::types::{Declared, Types};
use crate::domain::trees::{child, children};
use ward_analysis_api::domain::api::{ApiMember, ApiTypeKind};
use ward_analysis_api::domain::ir::SyntaxNode;

const TYPE: &str = "type_";
const VISIBILITY: &str = "visibility";
const CONSTANT: &str = "constantItem";

/// Reads the declarations of the file at `path`, whose text is `source`.
pub(super) struct FileReader<'a> {
    path: &'a str,
    refs: TypeRefs<'a>,
}

impl<'a> FileReader<'a> {
    pub(super) const fn new(path: &'a str, source: &'a str) -> Self {
        Self { path, refs: TypeRefs::new(source) }
    }

    /// Adds the items below `parent`, declared in the module `module`.
    pub(super) fn items(&self, parent: &SyntaxNode, module: &str, decls: &mut Decls) {
        for vis_item in children(parent, "item").filter_map(|item| child(item, "visItem")) {
            let public = is_pub(child(vis_item, VISIBILITY));
            for node in &vis_item.children {
                self.declaration(node, public, module, decls);
            }
        }
    }

    fn declaration(&self, node: &SyntaxNode, public: bool, module: &str, decls: &mut Decls) {
        match node.kind.as_str() {
            "module" => self.module(node, public, module, decls),
            "struct_" => decls.items.push(self.types().structure(node, &declared(ApiTypeKind::Class, public, module))),
            "union_" => decls.items.push(self.types().union(node, &declared(ApiTypeKind::Class, public, module))),
            "enumeration" => decls.items.push(self.types().enumeration(node, &declared(ApiTypeKind::Enum, public, module))),
            "trait_" => decls.items.push(self.types().trait_(node, &declared(ApiTypeKind::Interface, public, module))),
            "function_" => decls.tops.push(top(module, public, self.members().function(node, public, false))),
            CONSTANT | "staticItem" => {
                if let Some(member) = self.constant(node, public) {
                    decls.tops.push(top(module, public, member));
                }
            }
            "implementation" => self.implementation(node, module, decls),
            "useDeclaration" if public => decls.uses.extend(
                imports(node)
                    .into_iter()
                    .map(|found| Use { module: module.to_owned(), target: found.path, alias: found.alias }),
            ),
            _ => {}
        }
    }

    fn types(&self) -> Types<'a> {
        Types { path: self.path, refs: self.refs.clone() }
    }

    fn members(&self) -> Members<'a> {
        Members { path: self.path, refs: self.refs.clone() }
    }

    fn module(&self, node: &SyntaxNode, public: bool, parent: &str, decls: &mut Decls) {
        let path = format!("{parent}.{}", identifier(node));
        decls.modules.push(Module { path: path.clone(), public });
        self.items(node, &path, decls);
    }

    fn constant(&self, node: &SyntaxNode, public: bool) -> Option<ApiMember> {
        let name = child(node, "identifier")?;
        Some(self.members().field(identifier(node), child(node, TYPE)?, public, true, name))
    }

    fn implementation(&self, node: &SyntaxNode, module: &str, decls: &mut Decls) {
        let Some(inherent) = child(node, "inherentImpl") else {
            return;
        };
        let members = Members { path: self.path, refs: self.refs.with(variables(child(inherent, "genericParams"))) };
        let written = child(inherent, TYPE).map(|t| self.refs.text(t)).unwrap_or_default();
        let target = self.refs.reference(&written).erasure;
        let found = children(inherent, "associatedItem").filter_map(|item| associated(item, &members)).collect();
        let name = target.rsplit("::").next().unwrap_or_default().to_owned();
        decls.impls.push(Impl { module: module.to_owned(), name, members: found });
    }
}

fn associated(item: &SyntaxNode, members: &Members<'_>) -> Option<ApiMember> {
    let public = is_pub(child(item, VISIBILITY));
    if let Some(function) = child(item, "function_") {
        return Some(members.function(function, public, false));
    }
    let constant = child(item, CONSTANT)?;
    let name = child(constant, "identifier")?;
    Some(members.field(identifier(constant), child(constant, TYPE)?, public, true, name))
}

const fn declared(kind: ApiTypeKind, public: bool, module: &str) -> Declared<'_> {
    Declared { kind, public, module }
}

fn top(module: &str, public: bool, member: ApiMember) -> Top {
    Top { module: module.to_owned(), public, member }
}
