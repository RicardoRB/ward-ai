//! The crate, items, attributes and visibility.

use super::builder::{B, ch, field, named};
use super::readable::visibility_start;
use ward_frontend_core::infrastructure::rule_node::{J, r};
use tree_sitter::Node;

// The crate and its items.
impl B<'_, '_> {
    /// `crate`: inner attributes, items, EOF.
    pub(super) fn crate_(&self, root: Node) -> J {
        let mut out = self.item_list(&ch(root), "item");
        out.push(J::T(self.src.eof()));
        r(self.src, "crate", out)
    }

    /// Inner attributes and items of a module, crate, trait or impl body; attributes before an
    /// item go into it.
    pub(super) fn item_list(&self, kids: &[Node], kind: &'static str) -> Vec<J> {
        let mut out = Vec::new();
        let mut attrs = Vec::new();
        for &k in kids {
            match k.kind() {
                "inner_attribute_item" => out.push(self.inner_attr(k)),
                "attribute_item" => attrs.push(self.outer_attr(k)),
                "{" | "}" | "shebang" | ";" | "empty_statement" => {}
                _ => {
                    let mut item = std::mem::take(&mut attrs);
                    item.extend(self.item_body(k, kind));
                    out.push(r(self.src, kind, item));
                }
            }
        }
        out
    }

    fn item_body(&self, k: Node, kind: &str) -> Vec<J> {
        if let Some(mac) = self.macro_item(k) {
            return match kind {
                "item" => vec![r(self.src, "macroItem", vec![mac])],
                _ => vec![mac],
            };
        }
        let (vis, body) = self.vis_item_parts(k, kind);
        let mut out: Vec<J> = vis.into_iter().collect();
        if kind == "item" {
            out.push(body);
            return vec![r(self.src, "visItem", out)];
        }
        if kind == "externalItem" {
            out.extend(self.blanked_visibility(k));
            out.extend(self.safety(k));
        }
        out.push(body);
        out
    }

    /// `macroInvocationSemi` or `macroRulesDefinition` of an item position, or `None`.
    fn macro_item(&self, k: Node) -> Option<J> {
        match k.kind() {
            "macro_invocation" => {
                // In a declaration list the `;` after `m!(..)` is an `empty_statement`; ANTLR gives it to the call.
                let semi = k.next_sibling().filter(|n| !self.curly(k) && n.kind() == "empty_statement");
                let end = semi.map_or(k.end_byte(), |n| n.end_byte());
                Some(self.macro_semi(k, end))
            }
            "expression_statement" => {
                let inner = named(k)[0];
                (inner.kind() == "macro_invocation").then(|| self.macro_semi(inner, k.end_byte()))
            }
            "macro_definition" => Some(self.macro_rules(k)),
            _ => None,
        }
    }

    fn safety(&self, k: Node) -> Option<J> {
        let start = ch(k)
            .into_iter()
            .find(|c| c.kind() != "visibility_modifier")?
            .start_byte();
        let i = self.idx(start) - 1;
        let vis_end = ch(k)
            .into_iter()
            .find(|c| c.kind() == "visibility_modifier")
            .map_or(k.start_byte(), |v| v.end_byte());
        let tok = self.toks.get(i)?;
        let safe = tok.start >= vis_end
            && tok.kind == "NON_KEYWORD_IDENTIFIER"
            && &self.src.text[tok.start..tok.end] == "safe";
        safe.then(|| r(self.src, "safetyQualifier", vec![self.ident(i)]))
    }

    /// The visibility of a type of an extern block, which was blank for the parser.
    fn blanked_visibility(&self, k: Node) -> Option<J> {
        if k.kind() != "associated_type" {
            return None;
        }
        let end = self.idx(k.start_byte());
        let start = visibility_start(&self.toks, end)?;
        let mut out = vec![self.tok(start)];
        if start + 1 < end {
            out.extend(self.restriction(start + 1, end - 1));
        }
        Some(r(self.src, "visibility", out))
    }

    /// `( crate )`, `( self )`, `( super )` or `( in path )` from the tokens `open..=close`.
    fn restriction(&self, open: usize, close: usize) -> Vec<J> {
        let mut out = vec![self.tok(open), self.tok(open + 1)];
        let path = open + 2;
        if path < close {
            // A path of one keyword is a token, as `visibility` reads it.
            if path + 1 == close && !self.is_ident(path) {
                out.push(self.tok(path));
            } else {
                out.push(self.simple_path(self.toks[path].start, self.toks[close].start));
            }
        }
        out.push(self.tok(close));
        out
    }

    /// The visibility and the rule of an item.
    fn vis_item_parts(&self, k: Node, kind: &str) -> (Option<J>, J) {
        let vis = ch(k)
            .into_iter()
            .find(|c| c.kind() == "visibility_modifier")
            .map(|v| self.visibility(v));
        let body = match k.kind() {
            "mod_item" => self.module(k),
            "extern_crate_declaration" => self.extern_crate(k),
            "use_declaration" => self.use_declaration(k),
            "function_item" | "function_signature_item" => self.function(k),
            "type_item" | "associated_type" => self.type_alias(k),
            "struct_item" => r(self.src, "struct_", vec![self.struct_item(k)]),
            "enum_item" => self.enumeration(k),
            "union_item" => self.union_item(k),
            "const_item" => self.const_item(k),
            "static_item" => self.static_item(k),
            "trait_item" => self.trait_item(k),
            "impl_item" => r(self.src, "implementation", vec![self.impl_item(k)]),
            "foreign_mod_item" => self.extern_block(k),
            _ => r(self.src, "unknownItem", self.all(k)),
        };
        let body = match kind {
            "item" | "associatedItem" | "externalItem" => body,
            _ => body,
        };
        (vis, body)
    }

    /// `visibility`.
    pub(super) fn visibility(&self, v: Node) -> J {
        let mut out = Vec::new();
        let path = named(v)
            .into_iter()
            .find(|c| c.kind() == "scoped_identifier" || c.kind() == "identifier");
        let in_path = self
            .all(v)
            .iter()
            .enumerate()
            .any(|(k, _)| self.kind(self.idx(v.start_byte()) + k) == "'in'");
        let (mut i, end) = (self.idx(v.start_byte()), self.idx(v.end_byte()));
        while i < end {
            match path.filter(|p| in_path && self.toks[i].start == p.start_byte()) {
                Some(p) => {
                    out.push(self.simple_path(p.start_byte(), p.end_byte()));
                    i = self.idx(p.end_byte());
                }
                None => {
                    out.push(self.tok(i));
                    i += 1;
                }
            }
        }
        r(self.src, "visibility", out)
    }
}

// Attributes.
impl B<'_, '_> {
    /// `outerAttribute`.
    pub(super) fn outer_attr(&self, n: Node) -> J {
        self.attribute("outerAttribute", n)
    }

    /// `innerAttribute`.
    pub(super) fn inner_attr(&self, n: Node) -> J {
        self.attribute("innerAttribute", n)
    }

    fn attribute(&self, kind: &'static str, n: Node) -> J {
        let Some(attr) = named(n).into_iter().find(|c| c.kind() == "attribute") else {
            return r(self.src, kind, self.all(n));
        };
        let mut out = self.toks(n.start_byte(), attr.start_byte());
        out.push(self.attr(attr));
        out.extend(self.toks(attr.end_byte(), n.end_byte()));
        r(self.src, kind, out)
    }

    fn attr(&self, a: Node) -> J {
        if self.kind_at(a.start_byte()) == "'unsafe'" {
            return r(self.src, "attr", self.unsafe_attr(a));
        }
        let mut out = Vec::new();
        let value = field(a, "value");
        let path = ch(a).into_iter().find(|c| {
            c.is_named() && c.kind() != "token_tree" && value.is_none_or(|v| v.id() != c.id())
        });
        if let Some(p) = path {
            out.push(self.simple_path(p.start_byte(), p.end_byte()));
        }
        if let Some(tt) = field(a, "arguments") {
            out.push(r(self.src, "attrInput", vec![self.delim_token_tree(tt)]));
        } else if let Some(v) = value {
            let eq = self.tok(self.idx(v.start_byte()) - 1);
            out.push(r(self.src, "attrInput", vec![eq, self.expr(v)]));
        }
        r(self.src, "attr", out)
    }

    /// `unsafe ( path attrInput? )`, read from the tokens.
    fn unsafe_attr(&self, a: Node) -> Vec<J> {
        let start = self.idx(a.start_byte());
        let close = self.idx(a.end_byte()) - 1;
        let mut out = vec![self.tok(start), self.tok(start + 1)];
        let mut j = start + 2;
        while j < close && (self.is_ident(j) || self.kind(j) == "'::'") {
            j += 1;
        }
        let end = self.toks.get(j).map_or(a.end_byte(), |t| t.start);
        out.push(self.simple_path(self.toks[start + 2].start, end));
        if j < close {
            let inner_close = self.matching(j);
            let mut delim = vec![self.tok(j)];
            delim.extend(self.token_trees(j + 1, inner_close));
            delim.push(self.tok(inner_close));
            out.push(r(self.src, "attrInput", vec![r(self.src, "delimTokenTree", delim)]));
        }
        out.push(self.tok(close));
        out
    }
}

// Modules and imports.
impl B<'_, '_> {
    fn module(&self, k: Node) -> J {
        let mut out = Vec::new();
        let body = field(k, "body");
        let head_end = body.map_or(k.end_byte(), |b| b.start_byte());
        for i in self.idx(k.start_byte())..self.idx(head_end) {
            if self.toks[i].start < self.vis_end(k) {
                continue;
            }
            out.push(if self.is_ident(i) {
                self.ident(i)
            } else {
                self.tok(i)
            });
        }
        if let Some(b) = body {
            out.push(self.tok_at(b.start_byte()));
            out.extend(self.item_list(&ch(b), "item"));
            out.push(self.tok(self.idx(b.end_byte()) - 1));
        }
        r(self.src, "module", out)
    }

    fn vis_end(&self, k: Node) -> usize {
        ch(k)
            .into_iter()
            .find(|c| c.kind() == "visibility_modifier")
            .map_or(k.start_byte(), |v| v.end_byte())
    }

    fn extern_crate(&self, k: Node) -> J {
        let mut out = Vec::new();
        let (mut i, end) = (self.idx(self.vis_end(k)), self.idx(k.end_byte()));
        while i < end {
            match self.kind(i) {
                "'as'" => {
                    out.push(r(self.src, "asClause", vec![self.tok(i), self.ident(i + 1)]));
                    i += 2;
                }
                "'extern'" | "'crate'" if out.len() < 2 => {
                    out.push(self.tok(i));
                    i += 1;
                }
                "';'" => {
                    out.push(self.tok(i));
                    i += 1;
                }
                _ => {
                    out.push(r(self.src, "crateRef", vec![self.ident(i)]));
                    i += 1;
                }
            }
        }
        r(self.src, "externCrate", out)
    }

    fn use_declaration(&self, k: Node) -> J {
        let mut out = vec![self.tok(self.idx(self.vis_end(k)))];
        if let Some(arg) = field(k, "argument") {
            out.push(self.use_tree(arg));
        }
        out.push(self.tok(self.idx(k.end_byte()) - 1));
        r(self.src, "useDeclaration", out)
    }

    fn use_tree(&self, n: Node) -> J {
        let mut out = Vec::new();
        match n.kind() {
            "use_list" => self.use_list(n, &mut out),
            "scoped_use_list" => {
                let list = field(n, "list");
                if let Some(p) = field(n, "path") {
                    out.push(self.simple_path(p.start_byte(), p.end_byte()));
                }
                if let Some(l) = list {
                    out.push(self.tok(self.idx(l.start_byte()) - 1));
                    self.use_list(l, &mut out);
                }
            }
            "use_wildcard" => {
                let path = named(n).into_iter().next();
                let rest = path.map_or(n.start_byte(), |p| p.end_byte());
                if let Some(p) = path {
                    out.push(self.simple_path(p.start_byte(), p.end_byte()));
                }
                out.extend(self.toks(rest, n.end_byte()));
            }
            "use_as_clause" => {
                if let Some(p) = field(n, "path") {
                    out.push(self.simple_path(p.start_byte(), p.end_byte()));
                    let i = self.idx(p.end_byte());
                    out.push(self.tok(i));
                    out.push(self.ident(i + 1));
                }
            }
            _ => out.push(self.simple_path(n.start_byte(), n.end_byte())),
        }
        r(self.src, "useTree", out)
    }

    fn use_list(&self, l: Node, out: &mut Vec<J>) {
        for c in ch(l) {
            if c.is_named() {
                out.push(self.use_tree(c));
            } else {
                out.push(self.tok_at(c.start_byte()));
            }
        }
    }
}

// Functions and their parameters.
impl B<'_, '_> {
    /// `functionQualifiers` of the qualifier tokens, empty at `byte` when there are none.
    pub(super) fn qualifiers(&self, toks: Vec<J>, byte: usize) -> J {
        if toks.is_empty() {
            self.empty("functionQualifiers", byte)
        } else {
            r(self.src, "functionQualifiers", toks)
        }
    }

    /// The tokens of `function_modifiers`, with an ABI string as `abi`.
    pub(super) fn modifiers(&self, m: Node) -> Vec<J> {
        (self.idx(m.start_byte())..self.idx(m.end_byte()))
            .map(|i| {
                if self.kind(i).ends_with("STRING_LITERAL") {
                    r(self.src, "abi", vec![self.tok(i)])
                } else {
                    self.tok(i)
                }
            })
            .collect()
    }

    /// `function_`.
    fn function(&self, k: Node) -> J {
        let mut out = Vec::new();
        let mut quals = Vec::new();
        for c in ch(k) {
            match c.kind() {
                "visibility_modifier" | "->" => {}
                "function_modifiers" => quals = self.modifiers(c),
                "fn" => {
                    out.push(self.qualifiers(std::mem::take(&mut quals), c.start_byte()));
                    out.push(self.tok_at(c.start_byte()));
                }
                "identifier" | "metavariable" => out.push(self.ident_at(c.start_byte())),
                "type_parameters" => out.push(self.generic_params(c)),
                "parameters" => out.extend(self.parameters(c)),
                "where_clause" => out.push(self.where_clause(c)),
                "block" => out.push(self.block(c)),
                ";" => out.push(self.tok_at(c.start_byte())),
                _ if field(k, "return_type").is_some_and(|t| t.id() == c.id()) => {
                    let arrow = self.tok(self.idx(c.start_byte()) - 1);
                    out.push(r(self.src, "functionReturnType", vec![arrow, self.type_(c)]));
                }
                _ => {}
            }
        }
        r(self.src, "function_", out)
    }

    /// `(`, `functionParameters`, `)`.
    fn parameters(&self, p: Node) -> Vec<J> {
        let mut list = Vec::new();
        let mut attrs = Vec::new();
        for c in ch(p) {
            match c.kind() {
                "(" | ")" => {}
                "," => list.push(self.tok_at(c.start_byte())),
                "attribute_item" => attrs.push(self.outer_attr(c)),
                "self_parameter" => {
                    let mut param = std::mem::take(&mut attrs);
                    param.push(self.shorthand_self(c));
                    list.push(r(self.src, "selfParam", param));
                }
                "parameter" if field(c, "pattern").is_some_and(|x| x.kind() == "self") => {
                    let mut param = std::mem::take(&mut attrs);
                    param.push(r(self.src, "typedSelf", self.typed_self(c)));
                    list.push(r(self.src, "selfParam", param));
                }
                _ => {
                    let mut param = std::mem::take(&mut attrs);
                    param.push(self.function_param(c));
                    list.push(r(self.src, "functionParam", param));
                }
            }
        }
        let mut out = vec![self.tok_at(p.start_byte())];
        if !list.is_empty() {
            out.push(r(self.src, "functionParameters", list));
        }
        out.push(self.tok(self.idx(p.end_byte()) - 1));
        out
    }

    fn shorthand_self(&self, c: Node) -> J {
        let children = (self.idx(c.start_byte())..self.idx(c.end_byte()))
            .map(|i| {
                if self.kind(i) == "LIFETIME_OR_LABEL" || self.kind(i).starts_with("''") {
                    r(self.src, "lifetime", vec![self.tok(i)])
                } else {
                    self.tok(i)
                }
            })
            .collect();
        r(self.src, "shorthandSelf", children)
    }

    fn typed_self(&self, c: Node) -> Vec<J> {
        let mut out = Vec::new();
        if let Some(ty) = field(c, "type") {
            out.extend(self.toks(c.start_byte(), ty.start_byte()));
            out.push(self.type_(ty));
        }
        out
    }

    fn function_param(&self, c: Node) -> J {
        match c.kind() {
            "parameter" => {
                let mut out = Vec::new();
                let mutable = ch(c).into_iter().find(|x| x.kind() == "mutable_specifier");
                if let Some(p) = field(c, "pattern") {
                    out.push(self.pattern_with_mut(p, mutable));
                    out.push(self.tok_at(p.end_byte()));
                }
                if let Some(ty) = field(c, "type") {
                    out.push(self.type_(ty));
                }
                r(self.src, "functionParamPattern", out)
            }
            "variadic_parameter" => {
                let toks = self.all(c);
                if c.child_count() > 1 {
                    r(self.src, "functionParamPattern", toks)
                } else {
                    toks.into_iter().next().unwrap_or_else(|| self.tok_at(c.start_byte()))
                }
            }
            _ => self.type_(c),
        }
    }
}

// Type aliases and structs.
impl B<'_, '_> {
    fn type_alias(&self, k: Node) -> J {
        let mut out = Vec::new();
        for c in ch(k) {
            match c.kind() {
                "visibility_modifier" => {}
                "type" | "=" | ";" => out.push(self.tok_at(c.start_byte())),
                "type_identifier" if field(k, "name").is_some_and(|n| n.id() == c.id()) => {
                    out.push(self.ident_at(c.start_byte()));
                }
                "type_parameters" => out.push(self.generic_params(c)),
                "trait_bounds" => {
                    out.push(self.tok_at(c.start_byte()));
                    out.push(self.trait_bounds(c));
                }
                "where_clause" => out.push(self.where_clause(c)),
                _ => out.push(self.type_(c)),
            }
        }
        r(self.src, "typeAlias", out)
    }

    fn struct_item(&self, k: Node) -> J {
        let mut out = Vec::new();
        let mut tuple = false;
        for c in ch(k) {
            match c.kind() {
                "visibility_modifier" => {}
                "struct" | ";" => out.push(self.tok_at(c.start_byte())),
                "type_identifier" => out.push(self.ident_at(c.start_byte())),
                "type_parameters" => out.push(self.generic_params(c)),
                "where_clause" => out.push(self.where_clause(c)),
                "field_declaration_list" => out.extend(self.struct_fields(c)),
                "ordered_field_declaration_list" => {
                    tuple = true;
                    out.extend(self.tuple_fields(c));
                }
                _ => {}
            }
        }
        r(self.src, if tuple { "tupleStruct" } else { "structStruct" }, out)
    }

    /// `{`, `structFields`?, `}`.
    pub(super) fn struct_fields(&self, l: Node) -> Vec<J> {
        let mut list = Vec::new();
        let mut attrs = Vec::new();
        for c in ch(l) {
            match c.kind() {
                "{" | "}" => {}
                "," => list.push(self.tok_at(c.start_byte())),
                "attribute_item" => attrs.push(self.outer_attr(c)),
                _ => {
                    let mut f = std::mem::take(&mut attrs);
                    f.extend(self.struct_field(c));
                    list.push(r(self.src, "structField", f));
                }
            }
        }
        let mut out = vec![self.tok_at(l.start_byte())];
        if !list.is_empty() {
            out.push(r(self.src, "structFields", list));
        }
        out.push(self.tok(self.idx(l.end_byte()) - 1));
        out
    }

    fn struct_field(&self, c: Node) -> Vec<J> {
        let mut out = Vec::new();
        for x in ch(c) {
            match x.kind() {
                "visibility_modifier" => out.push(self.visibility(x)),
                "field_identifier" => out.push(self.ident_at(x.start_byte())),
                ":" => out.push(self.tok_at(x.start_byte())),
                _ => out.push(self.type_(x)),
            }
        }
        out
    }

    /// `(`, `tupleFields`?, `)`.
    pub(super) fn tuple_fields(&self, l: Node) -> Vec<J> {
        let mut list = Vec::new();
        let mut field_parts = Vec::new();
        for c in ch(l) {
            match c.kind() {
                "(" | ")" => {}
                "," => list.push(self.tok_at(c.start_byte())),
                "attribute_item" => field_parts.push(self.outer_attr(c)),
                "visibility_modifier" => field_parts.push(self.visibility(c)),
                _ => {
                    let mut f = std::mem::take(&mut field_parts);
                    f.push(self.type_(c));
                    list.push(r(self.src, "tupleField", f));
                }
            }
        }
        let mut out = vec![self.tok_at(l.start_byte())];
        if !list.is_empty() {
            out.push(r(self.src, "tupleFields", list));
        }
        out.push(self.tok(self.idx(l.end_byte()) - 1));
        out
    }
}
