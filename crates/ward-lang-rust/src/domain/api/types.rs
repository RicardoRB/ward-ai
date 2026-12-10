//! The structs, unions, enums and traits of one Rust file as API types.

use super::decls::Item;
use super::members::{Members, is_pub};
use super::refs::{TypeRefs, identifier, parameters, variables};
use crate::domain::trees::{child, children};
use ward_analysis_api::domain::api::{ApiMember, ApiType, ApiTypeKind, ApiTypeRef, ApiVisibility};
use ward_analysis_api::domain::ir::SyntaxNode;

const GENERICS: &str = "genericParams";
const TYPE: &str = "type_";
const VISIBILITY: &str = "visibility";

/// What a declaration is: its kind, whether it is `pub` and the module it is in.
pub(super) struct Declared<'m> {
    pub kind: ApiTypeKind,
    pub public: bool,
    pub module: &'m str,
}

/// Reads the types of the file at `path`.
pub(super) struct Types<'a> {
    pub path: &'a str,
    pub refs: TypeRefs<'a>,
}

impl Types<'_> {
    /// The struct of a `struct_` node, with its `pub` named and tuple fields.
    pub(super) fn structure(&self, node: &SyntaxNode, declared: &Declared<'_>) -> Item {
        let body = node.children.first().unwrap_or(node);
        let generics = child(body, GENERICS);
        let members = self.members(generics);
        let mut fields = named_fields(child(body, "structFields"), &members);
        fields.extend(tuple_fields(child(body, "tupleFields"), &members));
        self.item(body, declared, generics, fields, Vec::new())
    }

    /// The union of a `union_` node.
    pub(super) fn union(&self, node: &SyntaxNode, declared: &Declared<'_>) -> Item {
        let generics = child(node, GENERICS);
        let fields = named_fields(child(node, "structFields"), &self.members(generics));
        self.item(node, declared, generics, fields, Vec::new())
    }

    /// The enum of an `enumeration` node; its variants are static fields.
    pub(super) fn enumeration(&self, node: &SyntaxNode, declared: &Declared<'_>) -> Item {
        let generics = child(node, GENERICS);
        let members = self.members(generics);
        let variants = child(node, "enumItems")
            .map_or_else(Vec::new, |items| children(items, "enumItem").map(|item| members.variant(item)).collect());
        self.item(node, declared, generics, variants, Vec::new())
    }

    /// The trait of a `trait_` node; a method without a body is abstract.
    pub(super) fn trait_(&self, node: &SyntaxNode, declared: &Declared<'_>) -> Item {
        let generics = child(node, GENERICS);
        let members = self.members(generics);
        let functions = children(node, "associatedItem")
            .filter_map(|item| child(item, "function_"))
            .map(|function| members.function(function, true, true))
            .collect();
        let supertypes = child(node, "typeParamBounds")
            .map_or_else(Vec::new, |bounds| children(bounds, "typeParamBound").map(|b| self.refs.of(b)).collect());
        self.item(node, declared, generics, functions, supertypes)
    }

    fn members(&self, generics: Option<&SyntaxNode>) -> Members<'_> {
        Members { path: self.path, refs: self.refs.with(variables(generics)) }
    }

    fn item(
        &self,
        node: &SyntaxNode,
        declared: &Declared<'_>,
        generics: Option<&SyntaxNode>,
        members: Vec<ApiMember>,
        supertypes: Vec<ApiTypeRef>,
    ) -> Item {
        let at = Members { path: self.path, refs: self.refs.clone() }.at(child(node, "identifier").unwrap_or(node));
        Item {
            module: declared.module.to_owned(),
            public: declared.public,
            api: ApiType {
                name: identifier(node),
                kind: declared.kind,
                visibility: if declared.public { ApiVisibility::Public } else { ApiVisibility::Package },
                is_final: declared.kind != ApiTypeKind::Interface,
                is_sealed: false,
                is_abstract: false,
                type_parameters: parameters(&self.refs, generics),
                supertypes,
                members,
                location: at,
            },
        }
    }
}

fn named_fields(fields: Option<&SyntaxNode>, members: &Members<'_>) -> Vec<ApiMember> {
    fields.map_or_else(Vec::new, |node| {
        children(node, "structField")
            .filter(|field| is_pub(child(field, VISIBILITY)))
            .filter_map(|field| {
                let written = child(field, TYPE)?;
                Some(members.field(identifier(field), written, true, false, child(field, "identifier").unwrap_or(field)))
            })
            .collect()
    })
}

fn tuple_fields(fields: Option<&SyntaxNode>, members: &Members<'_>) -> Vec<ApiMember> {
    fields.map_or_else(Vec::new, |node| {
        children(node, "tupleField")
            .enumerate()
            .filter(|(_, field)| is_pub(child(field, VISIBILITY)))
            .filter_map(|(index, field)| Some(members.field(index.to_string(), child(field, TYPE)?, true, false, field)))
            .collect()
    })
}
