//! Class members: fields, constants, methods, properties, events, indexers, operators,
//! constructors and finalizers, and their parameters and bodies.

use super::builder::{B, ch, field, is_tok, named, is_value};
use super::expressions::Lv;
use super::node::{J, r};
use super::units::is_type_decl;
use tree_sitter::Node;

// Class bodies and member declarations.
impl B<'_, '_> {
    pub(super) fn class_body(&self, n: Node) -> J {
        let out = ch(n)
            .into_iter()
            .filter_map(|c| match c.kind() {
                "{" | "}" => Some(self.t(c)),
                _ if is_value(c) => Some(self.member_declaration(c)),
                _ => None,
            })
            .collect();
        r(self.src, "class_body", out)
    }

    fn member_declaration(&self, n: Node) -> J {
        let mut out = Vec::new();
        out.extend(self.attributes(n));
        out.extend(self.modifiers(n));
        out.push(r(self.src, "member_body", vec![self.member_body(n)]));
        r(self.src, "member_declaration", out)
    }

    fn member_body(&self, n: Node) -> J {
        match n.kind() {
            k if is_type_decl(k) => r(self.src, "type_declaration_body", vec![self.type_body(n)]),
            "field_declaration" => self.field_declaration(n),
            "event_field_declaration" => self.event_field(n),
            "event_declaration" => self.event_declaration(n),
            "method_declaration" => self.method_declaration(n),
            "constructor_declaration" => self.constructor_declaration(n),
            "destructor_declaration" => self.finalizer(n),
            "property_declaration" => self.property_declaration(n),
            "indexer_declaration" => self.indexer_declaration(n),
            "operator_declaration" => self.operator_declaration(n),
            "conversion_operator_declaration" => self.conversion_operator(n),
            "extension_declaration" => self.extension_declaration(n),
            _ => r(self.src, "member_body", Vec::new()),
        }
    }

    fn has_modifier(&self, n: Node, text: &str) -> bool {
        ch(n)
            .into_iter()
            .any(|c| c.kind() == "modifier" && self.text(c) == text)
    }
}

// Fields and variable declarators.
impl B<'_, '_> {
    fn field_declaration(&self, n: Node) -> J {
        let declaration = named(n)
            .into_iter()
            .find(|c| c.kind() == "variable_declaration");
        let semi = ch(n).into_iter().rev().find(|c| is_tok(*c, ";"));
        let Some(declaration) = declaration else {
            return r(self.src, "field_declaration", Vec::new());
        };
        let parts = named(declaration);
        if self.has_modifier(n, "const") {
            let mut out = vec![self.tk("'const'", const_at(self, n).0, const_at(self, n).1)];
            out.push(self.ty(parts[0]));
            out.push(self.constant_declarators(declaration));
            out.extend(semi.map(|s| self.t(s)));
            return r(self.src, "constant_declaration", out);
        }
        if self.has_modifier(n, "fixed") {
            let (s, e) = fixed_at(self, n);
            let mut out = vec![self.tk("'fixed'", s, e), self.ty(parts[0])];
            for c in ch(declaration).into_iter().skip(1) {
                if c.kind() == "," {
                    out.push(self.t(c));
                } else {
                    out.push(self.fixed_buffer_declarator(c));
                }
            }
            out.extend(semi.map(|s| self.t(s)));
            return r(self.src, "fixed_size_buffer_declaration", out);
        }
        let mut out = vec![self.ty(parts[0]), self.variable_declarators(declaration)];
        out.extend(semi.map(|s| self.t(s)));
        r(self.src, "field_declaration", out)
    }

    fn fixed_buffer_declarator(&self, n: Node) -> J {
        let mut out = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "identifier" => out.push(self.ident(c)),
                "bracketed_argument_list" => {
                    for b in ch(c) {
                        if b.kind() == "argument" {
                            out.push(self.constant_expression(named(b)[0]));
                        } else {
                            out.push(self.t(b));
                        }
                    }
                }
                _ => {}
            }
        }
        r(self.src, "fixed_size_buffer_declarator", out)
    }

    /// `variable_declarators` of a `variable_declaration`, after its type.
    pub(super) fn variable_declarators(&self, declaration: Node) -> J {
        let out = ch(declaration)
            .into_iter()
            .skip(1)
            .map(|c| {
                if c.kind() == "," {
                    self.t(c)
                } else {
                    self.variable_declarator(c)
                }
            })
            .collect();
        r(self.src, "variable_declarators", out)
    }

    fn variable_declarator(&self, n: Node) -> J {
        let mut out = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "=" => out.push(self.t(c)),
                "identifier" if out.is_empty() => out.push(self.ident(c)),
                _ => out.push(r(self.src, "variable_initializer", vec![self.initializer(c)])),
            }
        }
        r(self.src, "variable_declarator", out)
    }

    /// An expression, or an `array_initializer` for a braced initializer.
    pub(super) fn initializer(&self, n: Node) -> J {
        if n.kind() == "initializer_expression" {
            self.array_initializer(n)
        } else {
            self.expr_at(n, Lv::Expr)
        }
    }

    pub(super) fn constant_declarators(&self, declaration: Node) -> J {
        let out = ch(declaration)
            .into_iter()
            .skip(1)
            .map(|c| {
                if c.kind() == "," {
                    self.t(c)
                } else {
                    let mut d = Vec::new();
                    for p in ch(c) {
                        match p.kind() {
                            "=" => d.push(self.t(p)),
                            "identifier" if d.is_empty() => d.push(self.ident(p)),
                            _ => d.push(self.constant_expression(p)),
                        }
                    }
                    r(self.src, "constant_declarator", d)
                }
            })
            .collect();
        r(self.src, "constant_declarators", out)
    }

    pub(super) fn constant_expression(&self, n: Node) -> J {
        r(self.src, "constant_expression", vec![self.expr_at(n, Lv::Expr)])
    }
}

// Events and member names.
impl B<'_, '_> {
    fn event_field(&self, n: Node) -> J {
        let mut out = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "event" | ";" => out.push(self.t(c)),
                "variable_declaration" => {
                    out.push(self.ty(named(c)[0]));
                    out.push(self.variable_declarators(c));
                }
                _ => {}
            }
        }
        r(self.src, "event_declaration", out)
    }

    fn event_declaration(&self, n: Node) -> J {
        let mut out = Vec::new();
        let ty = field(n, "type");
        for c in ch(n) {
            match c.kind() {
                "event" => out.push(self.t(c)),
                "accessor_list" => out.extend(self.accessors(c)),
                "attribute_list" | "modifier" | "explicit_interface_specifier" => {}
                _ if ty.is_some_and(|t| t.id() == c.id()) => out.push(self.ty(c)),
                "identifier" => out.push(self.member_name(n, c)),
                _ => {}
            }
        }
        r(self.src, "event_declaration", out)
    }

    /// `member_name`: an explicit interface name, if any, then the name.
    fn member_name(&self, decl: Node, name: Node) -> J {
        let mut out = Vec::new();
        if let Some(spec) = ch(decl)
            .into_iter()
            .find(|c| c.kind() == "explicit_interface_specifier")
        {
            for c in ch(spec) {
                if c.kind() == "." {
                    out.push(self.t(c));
                } else {
                    self.member_name_segments(c, &mut out);
                }
            }
        }
        self.member_name_segments(name, &mut out);
        r(self.src, "member_name", out)
    }

    /// `<T, U>` of a method as the `type_argument_list` of its member name.
    fn type_parameters_as_arguments(&self, list: Node) -> J {
        let out = ch(list)
            .into_iter()
            .map(|c| {
                if is_value(c) {
                    let name = r(self.src, "type_name", vec![r(self.src, "namespace_or_type_name", vec![self.ident(named(c)[0])])]);
                    r(self.src, "type_argument", vec![r(self.src, "type_", vec![r(self.src, "non_array_type", vec![name])])])
                } else {
                    self.t(c)
                }
            })
            .collect();
        r(self.src, "type_argument_list", out)
    }

    fn member_name_segments(&self, n: Node, out: &mut Vec<J>) {
        if n.kind() == "alias_qualified_name" {
            let parts = ch(n);
            let alias = r(self.src,
                "alias_name",
                vec![if super::builder::CONTEXTUAL.contains(&self.text(parts[0])) {
                    r(self.src, "contextual_keyword", vec![self.t(parts[0])])
                } else {
                    self.t(parts[0])
                }],
            );
            out.push(r(self.src, "alias_qualifier", vec![alias, self.t(parts[1])]));
            self.name_segments(parts[2], out);
        } else if n.kind() == "qualified_name" {
            for c in ch(n) {
                if c.kind() == "." {
                    out.push(self.t(c));
                } else {
                    self.member_name_segments(c, out);
                }
            }
        } else {
            self.name_segments(n, out);
        }
    }
}

// Methods, constructors and finalizers.
impl B<'_, '_> {
    fn method_declaration(&self, n: Node) -> J {
        let mut out = Vec::new();
        let returns = field(n, "returns");
        let name = field(n, "name");
        // The grammar's `member_name` reads plain type parameters as a type argument list.
        let type_params = field(n, "type_parameters");
        let as_arguments = type_params.is_some_and(|l| {
            named(l).iter().all(|p| p.kind() == "type_parameter" && named(*p).len() == 1)
        });
        for c in ch(n) {
            match c.kind() {
                "type_parameter_list" if !as_arguments => out.push(self.type_parameter_list(c)),
                "parameter_list" => out.extend(self.parameters(c)),
                "type_parameter_constraints_clause" => out.push(self.constraints_clause(c)),
                "block" | "arrow_expression_clause" | ";" => {}
                _ if returns.is_some_and(|t| t.id() == c.id()) => out.push(self.return_type(c)),
                _ if name.is_some_and(|t| t.id() == c.id()) => {
                    let mut member = self.member_name(n, c);
                    if let (true, Some(list), J::R(_, kids)) = (as_arguments, type_params, &mut member) {
                        kids.push(self.type_parameters_as_arguments(list));
                    }
                    out.push(member);
                }
                _ => {}
            }
        }
        out.push(self.method_body(n));
        r(self.src, "method_declaration", out)
    }

    /// `method_body`: a block, an expression body with its `;`, or `;`.
    pub(super) fn method_body(&self, n: Node) -> J {
        let parts = ch(n);
        let mut out = Vec::new();
        for (i, &c) in parts.iter().enumerate() {
            match c.kind() {
                "block" => out.push(self.block(c)),
                "arrow_expression_clause" => {
                    out.extend(self.arrow(c));
                    if let Some(&semi) = parts.get(i + 1) {
                        out.push(self.t(semi));
                    }
                }
                ";" if out.is_empty() => out.push(self.t(c)),
                _ => {}
            }
        }
        r(self.src, "method_body", out)
    }

    /// `'=>' 'ref'? expression` of an expression body.
    fn arrow(&self, n: Node) -> Vec<J> {
        let parts = ch(n);
        let mut out = vec![self.t(parts[0])];
        let body = parts[1];
        if body.kind() == "ref_expression" {
            let inner = ch(body);
            out.push(self.t(inner[0]));
            out.push(self.expr_at(inner[1], Lv::Expr));
        } else {
            out.push(self.expr_at(body, Lv::Expr));
        }
        out
    }

    fn constructor_declaration(&self, n: Node) -> J {
        let mut out = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "identifier" => out.push(self.ident(c)),
                "parameter_list" => out.extend(self.parameters(c)),
                "constructor_initializer" => {
                    let mut init = Vec::new();
                    for p in ch(c) {
                        if p.kind() == "argument_list" {
                            init.extend(self.arguments(p));
                        } else {
                            init.push(self.t(p));
                        }
                    }
                    out.push(r(self.src, "constructor_initializer", init));
                }
                _ => {}
            }
        }
        out.push(self.method_body(n));
        r(self.src, "constructor_declaration", out)
    }

    fn finalizer(&self, n: Node) -> J {
        let mut out = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "~" => out.push(self.t(c)),
                "identifier" => out.push(self.ident(c)),
                "parameter_list" => out.extend(ch(c).into_iter().map(|p| self.t(p))),
                _ => {}
            }
        }
        out.push(self.method_body(n));
        r(self.src, "finalizer_declaration", out)
    }
}

// Properties, indexers and accessors.
impl B<'_, '_> {
    fn property_declaration(&self, n: Node) -> J {
        let ty = field(n, "type");
        let name = field(n, "name");
        let mut out = Vec::new();
        for c in ch(n) {
            if ty.is_some_and(|t| t.id() == c.id()) {
                out.push(self.ty(c));
            } else if name.is_some_and(|t| t.id() == c.id()) {
                out.push(self.member_name(n, c));
            }
        }
        out.push(self.property_body(n));
        r(self.src, "property_declaration", out)
    }

    /// `property_body`: accessors with an optional initializer, or an expression body.
    fn property_body(&self, n: Node) -> J {
        let parts = ch(n);
        let mut out = Vec::new();
        let mut started = false;
        for (i, &c) in parts.iter().enumerate() {
            match c.kind() {
                "accessor_list" => {
                    started = true;
                    out.extend(self.accessors(c));
                }
                "arrow_expression_clause" => {
                    started = true;
                    out.extend(self.arrow(c));
                }
                "=" | ";" if started => out.push(self.t(c)),
                _ if started && i > 0 && parts[i - 1].kind() == "=" => {
                    out.push(r(self.src, "variable_initializer", vec![self.initializer(c)]));
                }
                _ => {}
            }
        }
        r(self.src, "property_body", out)
    }

    /// The braces and `accessor_declaration` nodes of an accessor list.
    fn accessors(&self, n: Node) -> Vec<J> {
        ch(n)
            .into_iter()
            .map(|c| {
                if c.kind() == "accessor_declaration" {
                    self.accessor(c)
                } else {
                    self.t(c)
                }
            })
            .collect()
    }

    fn accessor(&self, n: Node) -> J {
        let mut out = Vec::new();
        out.extend(self.attributes(n));
        let mut body = Vec::new();
        let parts = ch(n);
        for (i, &c) in parts.iter().enumerate() {
            match c.kind() {
                "attribute_list" => {}
                "modifier" => out.push(r(self.src, "accessor_modifier", vec![self.t(ch(c)[0])])),
                "get" | "set" | "init" | "add" | "remove" => {
                    out.push(r(self.src, "accessor_keyword", vec![self.t(c)]));
                }
                "block" => body.push(self.block(c)),
                "arrow_expression_clause" => {
                    body.extend(self.arrow(c));
                    if let Some(&semi) = parts.get(i + 1) {
                        body.push(self.t(semi));
                    }
                }
                ";" if body.is_empty() => body.push(self.t(c)),
                _ => {}
            }
        }
        out.push(r(self.src, "accessor_body", body));
        r(self.src, "accessor_declaration", out)
    }

    fn indexer_declaration(&self, n: Node) -> J {
        let ty = field(n, "type");
        let mut out = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "this" => out.push(self.t(c)),
                "explicit_interface_specifier" => {
                    for p in ch(c) {
                        if p.kind() == "." {
                            out.push(self.t(p));
                        } else {
                            self.name_segments(p, &mut out);
                        }
                    }
                }
                "bracketed_parameter_list" => out.extend(self.parameters(c)),
                _ if ty.is_some_and(|t| t.id() == c.id()) => out.push(self.ty(c)),
                _ => {}
            }
        }
        out.push(self.property_body(n));
        r(self.src, "indexer_declaration", out)
    }
}

// Operators and extensions.
impl B<'_, '_> {
    fn operator_declaration(&self, n: Node) -> J {
        let ty = field(n, "type");
        let op = field(n, "operator");
        let mut out = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "operator" | "checked" => out.push(self.t(c)),
                "parameter_list" => out.extend(self.parameters(c)),
                _ if ty.is_some_and(|t| t.id() == c.id()) => out.push(self.ty(c)),
                _ if op.is_some_and(|t| t.id() == c.id()) => out.push(self.overloadable(c)),
                _ => {}
            }
        }
        out.push(self.method_body(n));
        r(self.src, "operator_declaration", out)
    }

    fn overloadable(&self, n: Node) -> J {
        let inner = match self.text(n) {
            "!" => vec![r(self.src, "logical_negation_operator", vec![self.t(n)])],
            ">>" => vec![r(self.src, "right_shift", self.split(n))],
            ">>>" => vec![r(self.src, "right_shift_unsigned", self.split(n))],
            ">>=" => vec![r(self.src, "right_shift_assignment", self.split(n))],
            ">>>=" => vec![r(self.src, "right_shift_unsigned_assignment", self.split(n))],
            _ => vec![self.t(n)],
        };
        r(self.src, "overloadable_operator", inner)
    }

    fn conversion_operator(&self, n: Node) -> J {
        let ty = field(n, "type");
        let mut out = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "implicit" | "explicit" | "operator" | "checked" => out.push(self.t(c)),
                "parameter_list" => out.extend(self.parameters(c)),
                _ if ty.is_some_and(|t| t.id() == c.id()) => out.push(self.ty(c)),
                _ => {}
            }
        }
        out.push(self.method_body(n));
        r(self.src, "operator_declaration", out)
    }

    fn extension_declaration(&self, n: Node) -> J {
        let mut out = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "extension" | "(" | ")" => out.push(self.t(c)),
                "receiver_parameter" => out.push(self.parameter(c)),
                "type_parameter_list" => out.push(self.type_parameter_list(c)),
                "parameter_list" => out.extend(self.parameters(c)),
                "type_parameter_constraints_clause" => out.push(self.constraints_clause(c)),
                "declaration_list" | "extension_body" => out.push(self.class_body(c)),
                _ => {}
            }
        }
        r(self.src, "extension_declaration", out)
    }
}

// Parameters and arguments.
impl B<'_, '_> {
    /// `'(' parameter_list? ')'` (or brackets) of a parameter list.
    pub(super) fn parameters(&self, n: Node) -> Vec<J> {
        let parts = ch(n);
        let mut out = Vec::new();
        let mut list = Vec::new();
        let mut loose = Vec::new();
        for c in parts {
            match c.kind() {
                "(" | "[" => out.push(self.t(c)),
                ")" | "]" => {
                    self.loose_parameter(&mut loose, &mut list);
                    if !list.is_empty() {
                        out.push(r(self.src, "parameter_list", std::mem::take(&mut list)));
                    }
                    out.push(self.t(c));
                }
                "," => {
                    self.loose_parameter(&mut loose, &mut list);
                    list.push(self.t(c));
                }
                "parameter" => list.push(self.parameter(c)),
                // tree-sitter lists a `params` parameter's parts in the list itself.
                _ => loose.push(c),
            }
        }
        out
    }

    /// The `parameter` of the loose parts of a `params` parameter, if there are any.
    fn loose_parameter(&self, loose: &mut Vec<Node>, list: &mut Vec<J>) {
        if loose.is_empty() {
            return;
        }
        let parts = std::mem::take(loose);
        let sections: Vec<J> = parts
            .iter()
            .filter(|c| c.kind() == "attribute_list")
            .map(|&c| self.attribute_section(c))
            .collect();
        let mut out = Vec::new();
        if !sections.is_empty() {
            out.push(r(self.src, "attributes", sections));
        }
        let rest: Vec<Node> = parts.into_iter().filter(|c| c.kind() != "attribute_list").collect();
        for (i, &c) in rest.iter().enumerate() {
            if !is_value(c) {
                out.push(r(self.src, "parameter_modifier", vec![self.t(c)]));
            } else if i + 1 == rest.len() {
                out.push(self.ident(c));
            } else {
                out.push(self.ty(c));
            }
        }
        list.push(r(self.src, "parameter", out));
    }

    pub(super) fn parameter(&self, n: Node) -> J {
        if self.text(n) == "__arglist" {
            return r(self.src, "parameter", vec![self.tk("'__arglist'", n.start_byte(), n.end_byte())]);
        }
        let ty = field(n, "type");
        let name = field(n, "name");
        let mut out = Vec::new();
        out.extend(self.attributes(n));
        let mut default = false;
        for c in ch(n) {
            match c.kind() {
                "attribute_list" => {}
                "modifier" | "this" | "ref" | "out" | "in" | "params" | "scoped" | "readonly" => {
                    out.push(r(self.src, "parameter_modifier", vec![self.t(leaf_of(c))]));
                }
                "=" => default = true,
                _ if default => {
                    let eq = ch(n).into_iter().find(|p| is_tok(*p, "=")).map(|p| self.t(p));
                    let mut d: Vec<J> = eq.into_iter().collect();
                    d.push(self.expr_at(c, Lv::Expr));
                    out.push(r(self.src, "default_argument", d));
                }
                _ if ty.is_some_and(|t| t.id() == c.id()) => out.push(self.ty(c)),
                _ if name.is_some_and(|t| t.id() == c.id()) => out.push(self.ident(c)),
                _ => {}
            }
        }
        r(self.src, "parameter", out)
    }

    /// `'(' argument_list? ')'` of an `argument_list` node.
    pub(super) fn arguments(&self, n: Node) -> Vec<J> {
        let parts = ch(n);
        let mut out = Vec::new();
        let mut list = Vec::new();
        for c in parts {
            match c.kind() {
                "(" | "[" => out.push(self.t(c)),
                ")" | "]" => {
                    if !list.is_empty() {
                        out.push(r(self.src, "argument_list", std::mem::take(&mut list)));
                    }
                    out.push(self.t(c));
                }
                "," => list.push(self.t(c)),
                _ => list.push(self.argument(c)),
            }
        }
        out
    }
}

fn leaf_of(n: Node) -> Node {
    if n.kind() == "modifier" { ch(n).first().copied().unwrap_or(n) } else { n }
}

fn const_at(b: &B, n: Node) -> (usize, usize) {
    modifier_at(b, n, "const")
}

fn fixed_at(b: &B, n: Node) -> (usize, usize) {
    modifier_at(b, n, "fixed")
}

fn modifier_at(b: &B, n: Node, text: &str) -> (usize, usize) {
    ch(n)
        .into_iter()
        .find(|c| c.kind() == "modifier" && b.text(*c) == text)
        .map_or((0, 0), |c| (c.start_byte(), c.end_byte()))
}
