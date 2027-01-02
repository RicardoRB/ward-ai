//! Enums, unions, constants, statics, traits, impls and extern blocks.

use super::builder::{B, ch, field};
use ward_frontend_core::infrastructure::rule_node::{J, r};
use tree_sitter::Node;

// Enums and constants.
impl B<'_, '_> {
    pub(super) fn enumeration(&self, k: Node) -> J {
        let mut out = Vec::new();
        for c in ch(k) {
            match c.kind() {
                "visibility_modifier" => {}
                "enum" => out.push(self.tok_at(c.start_byte())),
                "type_identifier" => out.push(self.ident_at(c.start_byte())),
                "type_parameters" => out.push(self.generic_params(c)),
                "where_clause" => out.push(self.where_clause(c)),
                "enum_variant_list" => out.extend(self.enum_items(c)),
                _ => {}
            }
        }
        r(self.src, "enumeration", out)
    }

    fn enum_items(&self, l: Node) -> Vec<J> {
        let mut list = Vec::new();
        let mut attrs = Vec::new();
        for c in ch(l) {
            match c.kind() {
                "{" | "}" => {}
                "," => list.push(self.tok_at(c.start_byte())),
                "attribute_item" => attrs.push(self.outer_attr(c)),
                _ => {
                    let mut item = std::mem::take(&mut attrs);
                    item.extend(self.enum_item(c));
                    list.push(r(self.src, "enumItem", item));
                }
            }
        }
        let mut out = vec![self.tok_at(l.start_byte())];
        if !list.is_empty() {
            out.push(r(self.src, "enumItems", list));
        }
        out.push(self.tok(self.idx(l.end_byte()) - 1));
        out
    }

    fn enum_item(&self, c: Node) -> Vec<J> {
        let mut out = Vec::new();
        for x in ch(c) {
            match x.kind() {
                "visibility_modifier" => out.push(self.visibility(x)),
                "identifier" => out.push(self.ident_at(x.start_byte())),
                "field_declaration_list" => {
                    out.push(r(self.src, "enumItemStruct", self.struct_fields(x)));
                }
                "ordered_field_declaration_list" => {
                    out.push(r(self.src, "enumItemTuple", self.tuple_fields(x)));
                }
                "=" => {}
                _ => {
                    let eq = self.tok(self.idx(x.start_byte()) - 1);
                    out.push(r(self.src, "enumItemDiscriminant", vec![eq, self.expr(x)]));
                }
            }
        }
        out
    }

    pub(super) fn union_item(&self, k: Node) -> J {
        let mut out = Vec::new();
        for c in ch(k) {
            match c.kind() {
                "visibility_modifier" => {}
                "union" => out.push(self.tok_at(c.start_byte())),
                "type_identifier" => out.push(self.ident_at(c.start_byte())),
                "type_parameters" => out.push(self.generic_params(c)),
                "where_clause" => out.push(self.where_clause(c)),
                "field_declaration_list" => out.extend(self.struct_fields(c)),
                _ => {}
            }
        }
        r(self.src, "union_", out)
    }

    pub(super) fn const_item(&self, k: Node) -> J {
        r(self.src, "constantItem", self.value_item(k))
    }

    pub(super) fn static_item(&self, k: Node) -> J {
        r(self.src, "staticItem", self.value_item(k))
    }
}

// Traits, impls and extern blocks.
impl B<'_, '_> {
    /// The children of a constant or static: keywords, name, type, value.
    fn value_item(&self, k: Node) -> Vec<J> {
        let mut out = Vec::new();
        let name = field(k, "name").map(|n| n.id());
        let ty = field(k, "type").map(|n| n.id());
        let value = field(k, "value").map(|n| n.id());
        for c in ch(k) {
            let id = Some(c.id());
            if c.kind() == "visibility_modifier" {
                continue;
            }
            if id == name {
                out.push(self.ident_at(c.start_byte()));
            } else if id == ty {
                out.push(self.type_(c));
            } else if id == value {
                out.push(self.expr(c));
            } else {
                out.extend(self.all(c));
            }
        }
        out
    }

    pub(super) fn trait_item(&self, k: Node) -> J {
        let mut out = Vec::new();
        for c in ch(k) {
            match c.kind() {
                "visibility_modifier" => {}
                "unsafe" | "trait" => out.push(self.tok_at(c.start_byte())),
                "type_identifier" => out.push(self.ident_at(c.start_byte())),
                "type_parameters" => out.push(self.generic_params(c)),
                "trait_bounds" => {
                    out.push(self.tok_at(c.start_byte()));
                    out.push(self.trait_bounds(c));
                }
                "where_clause" => out.push(self.where_clause(c)),
                "declaration_list" => out.extend(self.body(c, "associatedItem")),
                _ => out.extend(self.all(c)),
            }
        }
        r(self.src, "trait_", out)
    }

    /// `{`, inner attributes, items of `kind`, `}`.
    fn body(&self, l: Node, kind: &'static str) -> Vec<J> {
        let mut out = vec![self.tok_at(l.start_byte())];
        out.extend(self.item_list(&ch(l), kind));
        out.push(self.tok(self.idx(l.end_byte()) - 1));
        out
    }

    pub(super) fn impl_item(&self, k: Node) -> J {
        let mut out = Vec::new();
        let trait_ = field(k, "trait");
        let ty = field(k, "type").map(|n| n.id());
        for c in ch(k) {
            if trait_.is_some_and(|t| t.id() == c.id()) {
                out.push(self.type_path(c));
                continue;
            }
            match c.kind() {
                "type_parameters" => out.push(self.generic_params(c)),
                "where_clause" => out.push(self.where_clause(c)),
                "declaration_list" => out.extend(self.body(c, "associatedItem")),
                _ if Some(c.id()) == ty => out.push(self.type_(c)),
                _ => out.extend(self.all(c)),
            }
        }
        let kind = if trait_.is_some() {
            "traitImpl"
        } else {
            "inherentImpl"
        };
        r(self.src, kind, out)
    }

    pub(super) fn extern_block(&self, k: Node) -> J {
        let mut out = Vec::new();
        let body = field(k, "body");
        let head_end = body.map_or(k.end_byte(), |b| b.start_byte());
        for i in self.idx(k.start_byte())..self.idx(head_end) {
            if self.kind(i).ends_with("STRING_LITERAL") {
                out.push(r(self.src, "abi", vec![self.tok(i)]));
            } else {
                out.push(self.tok(i));
            }
        }
        if let Some(b) = body {
            out.extend(self.body(b, "externalItem"));
        }
        r(self.src, "externBlock", out)
    }
}
