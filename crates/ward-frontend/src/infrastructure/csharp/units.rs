//! The compilation unit: using directives, namespaces, attributes and type declarations.

use ward_frontend_core::infrastructure::source::Src;
use ward_frontend_core::infrastructure::repair::skip_trivia;
use super::builder::{B, ch, field, is_tok, named, is_value};
use super::preprocess::prepare;
use super::node::{J, r};
use tree_sitter::Node;

/// The tree-sitter kinds of a type declaration.
pub(super) fn is_type_decl(kind: &str) -> bool {
    matches!(
        kind,
        "class_declaration"
            | "struct_declaration"
            | "record_declaration"
            | "interface_declaration"
            | "enum_declaration"
            | "delegate_declaration"
    )
}

// Compilation units and namespaces.
impl B<'_, '_> {
    pub(super) fn compilation_unit(&self, root: Node) -> J {
        let mut out = Vec::new();
        self.namespace_members(root, &mut out);
        if out.is_empty() {
            return J::empty(self.src, &self.leaves, "compilation_unit", root.start_byte());
        }
        r(self.src, "compilation_unit", out)
    }

    /// The members of a compilation unit or namespace body, each in `namespace_member_declaration`
    /// except the extern alias directives; a file-scoped namespace's members follow it.
    fn namespace_members(&self, parent: Node, out: &mut Vec<J>) {
        for c in named(parent) {
            match c.kind() {
                "extern_alias_directive" => out.push(self.extern_alias(c)),
                "file_scoped_namespace_declaration" => {
                    out.push(member(self.src, self.file_scoped_namespace(c)));
                    self.namespace_members(c, out);
                }
                "using_directive" => out.push(member(self.src, self.using_directive(c))),
                "global_attribute" => out.push(member(self.src, self.global_attribute(c))),
                "namespace_declaration" => out.push(member(self.src, self.namespace(c))),
                "global_statement" => out.push(member(self.src, r(self.src,
                    "global_statement",
                    vec![self.statement(named(c)[0])],
                ))),
                k if is_type_decl(k) => out.push(member(self.src, self.type_declaration(c))),
                _ => {}
            }
        }
    }

    fn extern_alias(&self, n: Node) -> J {
        let parts = ch(n);
        r(self.src,
            "extern_alias_directive",
            parts
            .iter()
            .map(|&p| {
                if p.kind() == "identifier" {
                    self.ident(p)
                } else {
                    self.t(p)
                }
            })
            .collect(),
        )
    }

    fn file_scoped_namespace(&self, n: Node) -> J {
        let mut out = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "namespace" | ";" => out.push(self.t(c)),
                _ if field(n, "name").is_some_and(|f| f.id() == c.id()) => {
                    out.push(self.qualified_identifier(c));
                }
                _ => {}
            }
        }
        r(self.src, "file_scoped_namespace_declaration", out)
    }

    fn namespace(&self, n: Node) -> J {
        let mut out = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "namespace" | ";" => out.push(self.t(c)),
                "declaration_list" => out.push(self.namespace_body(c)),
                _ if field(n, "name").is_some_and(|f| f.id() == c.id()) => {
                    out.push(self.qualified_identifier(c));
                }
                _ => {}
            }
        }
        r(self.src, "namespace_declaration", out)
    }

    fn namespace_body(&self, n: Node) -> J {
        let parts = ch(n);
        let mut out = vec![self.t(parts[0])];
        self.namespace_members(n, &mut out);
        out.push(self.t(parts[parts.len() - 1]));
        r(self.src, "namespace_body", out)
    }

    /// `identifier ('.' identifier)*` of a namespace name.
    pub(super) fn qualified_identifier(&self, n: Node) -> J {
        let mut out = Vec::new();
        self.dotted(n, &mut out);
        r(self.src, "qualified_identifier", out)
    }

    fn dotted(&self, n: Node, out: &mut Vec<J>) {
        if n.kind() == "qualified_name" {
            for c in ch(n) {
                if c.kind() == "." {
                    out.push(self.t(c));
                } else {
                    self.dotted(c, out);
                }
            }
        } else {
            out.push(self.ident(n));
        }
    }

    fn using_directive(&self, n: Node) -> J {
        let mut out = Vec::new();
        let alias = field(n, "name");
        for c in ch(n) {
            match c.kind() {
                "global" | "using" | "static" | "unsafe" | "=" | ";" => out.push(self.t(c)),
                _ if alias.is_some_and(|a| a.id() == c.id()) => out.push(self.ident(c)),
                _ if alias.is_some() => out.push(self.ty(c)),
                _ => out.push(self.namespace_or_type_name(c)),
            }
        }
        r(self.src, "using_directive", out)
    }
}

// Attributes.
impl B<'_, '_> {
    fn global_attribute(&self, n: Node) -> J {
        let parts = ch(n);
        let mut out = vec![self.t(parts[0])];
        let mut list = Vec::new();
        let mut i = 1;
        while i < parts.len() {
            let c = parts[i];
            if c.kind() == "identifier" || is_tok(c, "assembly") || is_tok(c, "module") {
                let target = r(self.src,
                    "global_attribute_target",
                    vec![r(self.src, "identifier", vec![self.tk("Simple_Identifier", c.start_byte(), c.end_byte())])],
                );
                out.push(r(self.src,
                    "global_attribute_target_specifier",
                    vec![target, self.t(parts[i + 1])],
                ));
                i += 2;
                continue;
            }
            match c.kind() {
                "attribute" => list.push(self.attribute(c)),
                "," => list.push(self.t(c)),
                "]" => {
                    out.push(r(self.src, "attribute_list", std::mem::take(&mut list)));
                    out.push(self.t(c));
                }
                _ => {}
            }
            i += 1;
        }
        r(self.src, "global_attribute_section", out)
    }

    /// `attributes` over the leading `attribute_list` nodes of a declaration, if any.
    pub(super) fn attributes(&self, n: Node) -> Option<J> {
        let sections: Vec<J> = ch(n)
            .into_iter()
            .take_while(|c| c.kind() == "attribute_list")
            .map(|c| self.attribute_section(c))
            .collect();
        (!sections.is_empty()).then(|| r(self.src, "attributes", sections))
    }

    pub(super) fn attribute_section(&self, n: Node) -> J {
        let mut out = Vec::new();
        let mut list = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "[" => out.push(self.t(c)),
                "attribute_target_specifier" => out.push(self.attribute_target(c)),
                "attribute" => list.push(self.attribute(c)),
                "," => list.push(self.t(c)),
                "]" => {
                    out.push(r(self.src, "attribute_list", std::mem::take(&mut list)));
                    out.push(self.t(c));
                }
                _ => {}
            }
        }
        r(self.src, "attribute_section", out)
    }

    fn attribute_target(&self, n: Node) -> J {
        let parts = ch(n);
        let target = parts[0];
        let text = self.text(target);
        let inner = if super::builder::CONTEXTUAL.contains(&text) || text == "_" {
            self.ident(target)
        } else if text.chars().next().is_some_and(char::is_alphabetic) && is_keyword(text) {
            r(self.src, "keyword", vec![self.t(target)])
        } else {
            r(self.src, "identifier", vec![self.tk("Simple_Identifier", target.start_byte(), target.end_byte())])
        };
        r(self.src,
            "attribute_target_specifier",
            vec![r(self.src, "attribute_target", vec![inner]), self.t(parts[1])],
        )
    }

    fn attribute(&self, n: Node) -> J {
        let mut out = Vec::new();
        for c in ch(n) {
            if c.kind() == "attribute_argument_list" {
                out.push(self.attribute_arguments(c));
            } else {
                out.push(r(self.src, "attribute_name", vec![self.type_name(c)]));
            }
        }
        r(self.src, "attribute", out)
    }

    fn attribute_arguments(&self, n: Node) -> J {
        let out = ch(n)
            .into_iter()
            .map(|c| {
                if c.kind() == "attribute_argument" {
                    self.attribute_argument(c)
                } else {
                    self.t(c)
                }
            })
            .collect();
        r(self.src, "attribute_arguments", out)
    }

    fn attribute_argument(&self, n: Node) -> J {
        let parts = ch(n);
        let mut out = Vec::new();
        let last = parts[parts.len() - 1];
        for &c in &parts[..parts.len() - 1] {
            if c.kind() == "identifier" {
                out.push(self.ident(c));
            } else {
                out.push(self.t(c));
            }
        }
        out.push(self.expr_at(last, super::expressions::Lv::NonAssign));
        r(self.src, "attribute_argument", out)
    }
}

// Type declarations.
impl B<'_, '_> {
    /// `type_declaration`: attributes, modifiers and the body.
    pub(super) fn type_declaration(&self, n: Node) -> J {
        let mut out = Vec::new();
        out.extend(self.attributes(n));
        out.extend(self.modifiers(n));
        out.push(r(self.src, "type_declaration_body", vec![self.type_body(n)]));
        r(self.src, "type_declaration", out)
    }

    /// The `modifier` nodes of a declaration; `const`, `event` and `fixed` are not modifiers.
    pub(super) fn modifiers(&self, n: Node) -> Vec<J> {
        ch(n)
            .into_iter()
            .filter(|c| c.kind() == "modifier" || (c.kind() == "ref" && n.kind() == "struct_declaration"))
            .filter(|c| !matches!(self.text(*c), "const" | "fixed"))
            .map(|c| r(self.src, "modifier", vec![self.t(ch(c).first().copied().unwrap_or(c))]))
            .chain(ref_type_of(n).into_iter().flat_map(|t| {
                // `ref readonly T` of a member: the grammar reads `ref` and `readonly` as modifiers.
                ch(t)
                    .into_iter()
                    .filter(|c| !is_value(*c))
                    .map(|c| r(self.src, "modifier", vec![self.t(c)]))
            }))
            .collect()
    }

    pub(super) fn type_body(&self, n: Node) -> J {
        match n.kind() {
            "enum_declaration" => self.enum_declaration(n),
            "delegate_declaration" => self.delegate_declaration(n),
            _ => self.class_like(n),
        }
    }

    fn class_like(&self, n: Node) -> J {
        let kind = match n.kind() {
            "struct_declaration" => "struct_declaration",
            "record_declaration" => "record_declaration",
            "interface_declaration" => "interface_declaration",
            _ => "class_declaration",
        };
        let union = ch(n).iter().any(|c| c.kind() == "class" && self.text(*c) == "union");
        let kind = if union { "union_declaration" } else { kind };
        let mut out = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "class" | "struct" | "record" | "interface" | ";" => out.push(self.t(c)),
                "identifier" => out.push(self.ident(c)),
                "type_parameter_list" => out.push(self.type_parameter_list(c)),
                "parameter_list" => out.push(r(self.src, "primary_parameters", self.parameters(c))),
                "base_list" if union => out.extend(self.union_base(c)),
                "base_list" => out.push(self.class_base(c)),
                "type_parameter_constraints_clause" => out.push(self.constraints_clause(c)),
                "declaration_list" => out.push(self.class_body(c)),
                _ => {}
            }
        }
        if ch(n).iter().any(|c| c.kind() == "declaration_list") {
            out.extend(self.dropped_semicolon(n));
        }
        r(self.src, kind, out)
    }

    fn class_base(&self, n: Node) -> J {
        let mut out = Vec::new();
        for c in ch(n) {
            match c.kind() {
                ":" | "," => out.push(self.t(c)),
                "argument_list" => {
                    if let Some(J::R(_, base)) = out.last_mut() {
                        base.extend(self.arguments(c));
                    }
                }
                "primary_constructor_base_type" => {
                    let parts = named(c);
                    let mut base = vec![self.type_name(parts[0])];
                    base.extend(self.arguments(parts[1]));
                    out.push(r(self.src, "base_type", base));
                }
                _ => out.push(r(self.src, "base_type", vec![self.type_name(c)])),
            }
        }
        r(self.src, "class_base", out)
    }

    /// The base list of a union (see `newer::rewrite`): its case list, with the `)` that the
    /// rewrite blanked, and then the interfaces it implements.
    fn union_base(&self, n: Node) -> Vec<J> {
        let parts = ch(n);
        let Some(first) = parts.get(1) else { return Vec::new() };
        // Directives and false branches may stand before the `)`.
        let code = prepare(self.src.text).text;
        let mut end = first.end_byte();
        let mut cases = 1;
        let close = loop {
            let at = skip_trivia(&code, end);
            if !code[at..].starts_with(',') {
                break at;
            }
            let Some(case) = parts.get(cases + 2) else { break at };
            (cases, end) = (cases + 2, case.end_byte());
        };
        let mut out: Vec<J> = parts
            .iter()
            .take(cases + 1)
            .map(|&c| if c.is_named() { self.ty(c) } else { self.t(c) })
            .collect();
        out.push(self.tk("')'", close, close + 1));
        let mut union = vec![r(self.src, "union_cases", out)];
        let interfaces = &parts[cases + 1..];
        if !interfaces.is_empty() {
            union.push(r(self.src, "class_base", interfaces.iter().map(|&c| self.base_part(c)).collect()));
        }
        union
    }

    fn base_part(&self, c: Node) -> J {
        if c.is_named() { r(self.src, "base_type", vec![self.type_name(c)]) } else { self.t(c) }
    }
}

// Enums.
impl B<'_, '_> {
    fn enum_declaration(&self, n: Node) -> J {
        let mut out = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "enum" | ";" => out.push(self.t(c)),
                "identifier" => out.push(self.ident(c)),
                "base_list" => {
                    for b in ch(c) {
                        if b.kind() == ":" {
                            out.push(self.t(b));
                        } else {
                            out.push(self.ty(b));
                        }
                    }
                }
                "enum_member_declaration_list" => out.push(self.enum_body(c)),
                _ => {}
            }
        }
        out.extend(self.dropped_semicolon(n));
        r(self.src, "enum_declaration", out)
    }

    /// The `;` after a type body, which tree-sitter leaves out of the tree.
    fn dropped_semicolon(&self, n: Node) -> Option<J> {
        let last = ch(n).last().copied()?;
        if last.kind() == ";" {
            return None;
        }
        // The semicolon may sit inside the node's span or just after it.
        let after = &self.src.text[last.end_byte()..];
        let skip = after.len() - after.trim_start().len();
        let at = last.end_byte() + skip;
        after[skip..].starts_with(';').then(|| self.tk("';'", at, at + 1))
    }

    fn enum_body(&self, n: Node) -> J {
        let out = ch(n)
            .into_iter()
            .map(|c| {
                if c.kind() == "enum_member_declaration" {
                    self.enum_member(c)
                } else {
                    self.t(c)
                }
            })
            .collect();
        r(self.src, "enum_body", out)
    }

    fn enum_member(&self, n: Node) -> J {
        let mut out = Vec::new();
        out.extend(self.attributes(n));
        let mut value = false;
        for c in ch(n) {
            match c.kind() {
                "attribute_list" => {}
                "=" => {
                    value = true;
                    out.push(self.t(c));
                }
                _ if value => out.push(self.constant_expression(c)),
                _ => out.push(self.ident(c)),
            }
        }
        r(self.src, "enum_member_declaration", out)
    }
}

// Delegates and type parameters.
impl B<'_, '_> {
    fn delegate_declaration(&self, n: Node) -> J {
        let mut out = Vec::new();
        let ret = field(n, "type");
        for c in ch(n) {
            match c.kind() {
                "delegate" | ";" => out.push(self.t(c)),
                "attribute_list" | "modifier" => {}
                "type_parameter_list" => out.push(self.type_parameter_list(c)),
                "parameter_list" => out.extend(self.parameters(c)),
                "type_parameter_constraints_clause" => out.push(self.constraints_clause(c)),
                _ if ret.is_some_and(|t| t.id() == c.id()) => out.push(self.return_type(c)),
                "identifier" => out.push(self.ident(c)),
                _ => {}
            }
        }
        r(self.src, "delegate_declaration", out)
    }

    pub(super) fn type_parameter_list(&self, n: Node) -> J {
        let out = ch(n)
            .into_iter()
            .map(|c| {
                if c.kind() == "type_parameter" {
                    self.type_parameter_declaration(c)
                } else {
                    self.t(c)
                }
            })
            .collect();
        r(self.src, "type_parameter_list", out)
    }

    fn type_parameter_declaration(&self, n: Node) -> J {
        let mut out = Vec::new();
        out.extend(self.attributes(n));
        for c in ch(n) {
            match c.kind() {
                "in" | "out" => out.push(r(self.src, "variance_annotation", vec![self.t(c)])),
                "identifier" => out.push(r(self.src, "type_parameter", vec![self.ident(c)])),
                _ => {}
            }
        }
        r(self.src, "type_parameter_declaration", out)
    }

    pub(super) fn constraints_clause(&self, n: Node) -> J {
        let mut out = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "where" | ":" | "," => out.push(self.t(c)),
                "identifier" => out.push(r(self.src, "type_parameter", vec![self.ident(c)])),
                "type_parameter_constraint" => out.push(self.constraint(c)),
                _ => {}
            }
        }
        r(self.src, "type_parameter_constraints_clause", out)
    }

    /// The byte ranges of the words of `n`.
    fn words(&self, n: Node) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        let mut start = None;
        for (i, c) in self.text(n).char_indices() {
            match (c.is_whitespace(), start) {
                (false, None) => start = Some(i),
                (true, Some(s)) => {
                    out.push((n.start_byte() + s, n.start_byte() + i));
                    start = None;
                }
                _ => {}
            }
        }
        if let Some(s) = start {
            out.push((n.start_byte() + s, n.end_byte()));
        }
        out
    }

    fn constraint(&self, n: Node) -> J {
        let mut out = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "constructor_constraint" => out.extend(ch(c).into_iter().map(|t| self.t(t))),
                "?" => out.push(r(self.src, "nullable_type_annotation", vec![self.t(c)])),
                "class" | "struct" | "notnull" | "unmanaged" | "default" | "allows" | "ref" => {
                    out.push(self.t(c));
                }
                "identifier" if matches!(self.text(c), "notnull" | "unmanaged") => {
                    out.push(self.t(c));
                }
                "identifier" if self.text(c) == "default" => {
                    out.push(self.tk("'default'", c.start_byte(), c.end_byte()));
                }
                // `allows ref struct`, which the frontend fed to tree-sitter as one identifier.
                "identifier" if self.text(c).starts_with("allows") => {
                    out.extend(self.words(c).into_iter().map(|(s, e)| {
                        let word = &self.src.text[s..e];
                        self.tk(&format!("'{word}'"), s, e)
                    }));
                }
                _ => out.push(self.ty(c)),
            }
        }
        r(self.src, "type_parameter_constraint", out)
    }
}

fn member(src: &Src, j: J) -> J {
    r(src, "namespace_member_declaration", vec![j])
}

/// The keywords of the `keyword` rule.
fn is_keyword(text: &str) -> bool {
    const KEYWORDS: &[&str] = &[
        "abstract", "as", "base", "bool", "break", "byte", "case", "catch", "char", "checked",
        "class", "const", "continue", "decimal", "default", "delegate", "do", "double", "else",
        "enum", "event", "explicit", "extern", "false", "finally", "fixed", "float", "for",
        "foreach", "goto", "if", "implicit", "in", "int", "interface", "internal", "is", "lock",
        "long", "namespace", "new", "null", "object", "operator", "out", "override", "params",
        "private", "protected", "public", "readonly", "ref", "return", "sbyte", "sealed", "short",
        "sizeof", "stackalloc", "static", "string", "struct", "switch", "this", "throw", "true",
        "try", "typeof", "uint", "ulong", "unchecked", "unsafe", "ushort", "using", "virtual",
        "void", "volatile", "while",
    ];
    KEYWORDS.contains(&text)
}

/// The `ref_type` a member declares as its type or return type.
pub(super) fn ref_type_of(n: Node) -> Option<Node> {
    let declaration = named(n).into_iter().find(|c| c.kind() == "variable_declaration");
    let ty = field(n, "type")
        .or_else(|| field(n, "returns"))
        .or_else(|| declaration.and_then(|d| field(d, "type")))?;
    (ty.kind() == "ref_type").then_some(ty)
}
