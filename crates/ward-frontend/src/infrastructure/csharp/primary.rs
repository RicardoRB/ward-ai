//! Primary expressions: names, literals, access chains, creations and the keyword expressions.

use ward_frontend_core::infrastructure::source::Src;
use super::builder::{B, ch, field, is_tok, named, is_value};
use super::expressions::Lv;
use super::node::{J, r};
use tree_sitter::Node;

/// The children of a null-conditional access: the receiver, the `?` and what follows it.
const NULL_CONDITIONAL_MIN_CHILDREN: usize = 3;

/// One suffix of an access chain, from the innermost to the outermost.
pub(super) enum Op<'t> {
    /// `.` or `->` and a name.
    Member(Node<'t>, Node<'t>),
    Invoke(Node<'t>),
    Index(Node<'t>),
    /// `?` and a member or element binding.
    Conditional(Node<'t>, Node<'t>),
    /// A postfix `++`, `--` or `!`.
    Postfix(Node<'t>),
}

pub(super) fn is_chain(kind: &str) -> bool {
    matches!(
        kind,
        "member_access_expression"
            | "invocation_expression"
            | "element_access_expression"
            | "conditional_access_expression"
            | "postfix_unary_expression"
    )
}

// Primary expressions and member chains.
impl B<'_, '_> {
    /// A `primary_expression` node.
    pub(super) fn primary(&self, n: Node) -> J {
        if is_chain(n.kind()) {
            return self.chain(n);
        }
        let inner = match n.kind() {
            "identifier" => r(self.src, "simple_name", vec![self.ident(n)]),
            "generic_name" => {
                let parts = named(n);
                r(self.src,
                    "simple_name",
                    vec![self.ident(parts[0]), self.type_argument_list(parts[1])],
                )
            }
            "string_literal" if self.is_empty_interpolated(n) => {
                self.interpolated_between(n, n.start_byte() - 1)
            }
            "integer_literal" | "real_literal" | "character_literal" | "string_literal"
            | "verbatim_string_literal" | "raw_string_literal" => r(self.src, "literal", vec![self.t(n)]),
            "boolean_literal" => r(self.src, "literal", vec![r(self.src, "boolean_literal", vec![self.t(n)])]),
            "null_literal" => r(self.src, "literal", vec![r(self.src, "null_literal", vec![self.t(n)])]),
            "interpolated_string_expression" => self.interpolated(n),
            "parenthesized_expression" if let Some(tuple) = self.generic_test_as_tuple(n) => {
                tuple
            }
            "parenthesized_expression" => {
                let parts = ch(n);
                r(self.src,
                    "parenthesized_expression",
                    vec![self.t(parts[0]), self.expr_at(parts[1], Lv::Expr), self.t(parts[2])],
                )
            }
            "tuple_expression" => self.tuple_expression(n),
            "this" => r(self.src, "this_access", vec![self.t(n)]),
            // `[k]` of an index initializer read as an expression: a collection expression.
            "element_binding_expression" => {
                let out = ch(n)
                    .into_iter()
                    .map(|c| match c.kind() {
                        "[" | "]" | "," => self.t(c),
                        _ => r(self.src, "collection_element", vec![self.expr_at(named(c)[0], Lv::Expr)]),
                    })
                    .collect();
                r(self.src, "collection_expression", out)
            }
            "object_creation_expression" | "implicit_object_creation_expression" => {
                self.object_creation(n)
            }
            "array_creation_expression" | "implicit_array_creation_expression" => {
                self.array_creation(n)
            }
            "anonymous_object_creation_expression" => self.anonymous_object(n),
            "typeof_expression" => self.typeof_expression(n),
            "sizeof_expression" => {
                let parts = ch(n);
                r(self.src,
                    "sizeof_expression",
                    vec![
                        self.t(parts[0]),
                        self.t(parts[1]),
                        r(self.src, "unmanaged_type", vec![self.ty(parts[2])]),
                        self.t(parts[3]),
                    ],
                )
            }
            "checked_expression" => {
                let parts = ch(n);
                let kind = if self.text(parts[0]) == "checked" {
                    "checked_expression"
                } else {
                    "unchecked_expression"
                };
                r(self.src,
                    kind,
                    vec![self.t(parts[0]), self.t(parts[1]), self.expr_at(parts[2], Lv::Expr), self.t(parts[3])],
                )
            }
            "default_expression" => self.default_expression(n),
            "anonymous_method_expression" => self.anonymous_method(n),
            "stackalloc_expression" | "implicit_stackalloc_expression" => self.stackalloc(n),
            "collection_expression" => self.collection(n),
            "makeref_expression" | "reftype_expression" | "refvalue_expression" => {
                self.ref_keyword_expression(n)
            }
            "predefined_type" => r(self.src, "predefined_type", vec![self.t(n)]),
            "qualified_name" => return self.qualified_as_primary(n),
            _ => r(self.src, "simple_name", vec![self.ident(n)]),
        };
        r(self.src, "primary_expression", vec![inner])
    }

    /// A dotted type name read as an expression: nested member accesses.
    fn qualified_as_primary(&self, n: Node) -> J {
        if n.kind() != "qualified_name" {
            return self.primary(n);
        }
        let qualifier = field(n, "qualifier").unwrap_or(n);
        let name = field(n, "name").unwrap_or(n);
        let dot = ch(n).into_iter().find(|c| is_tok(*c, ".")).unwrap_or(n);
        let mut out = vec![self.qualified_as_primary(qualifier), self.t(dot)];
        self.member_name_parts(name, &mut out);
        r(self.src, "primary_expression", out)
    }

    /// `identifier type_argument_list?` of a member name.
    pub(super) fn member_name_parts(&self, name: Node, out: &mut Vec<J>) {
        if name.kind() == "generic_name" {
            let parts = named(name);
            out.push(self.ident(parts[0]));
            out.push(self.type_argument_list(parts[1]));
        } else {
            out.push(self.ident(name));
        }
    }

    fn chain(&self, n: Node) -> J {
        let mut ops = Vec::new();
        let base = unroll(n, &mut ops);
        ops.reverse();
        self.chain_with(base, ops)
    }

    /// The chain of `ops`, innermost first, on `base`.
    pub(super) fn chain_with(&self, base: Node, ops: Vec<Op>) -> J {
        let mut rest = ops.into_iter().peekable();
        let current = match (base.kind(), rest.peek()) {
            ("predefined_type" | "alias_qualified_name" | "base", Some(Op::Member(dot, name))) => {
                let (dot, name) = (*dot, *name);
                rest.next();
                self.chain_head(base, dot, name)
            }
            ("base", Some(Op::Index(list))) => {
                let list = *list;
                rest.next();
                let mut out = vec![self.t(base)];
                out.extend(self.bracket_arguments(list));
                r(self.src, "primary_expression", vec![r(self.src, "base_access", out)])
            }
            _ => self.primary(base),
        };
        self.chain_from(current, rest)
    }

    /// The remaining accesses of a chain on an already built receiver.
    pub(super) fn chain_from<'t>(
        &self,
        mut current: J,
        mut rest: std::iter::Peekable<std::vec::IntoIter<Op<'t>>>,
    ) -> J {
        let mut open: Option<Vec<J>> = None;
        while let Some(op) = rest.next() {
            match op {
                Op::Conditional(q, binding) => {
                    if let Some(node) = open.take() {
                        current = r(self.src, "primary_expression", node);
                    }
                    let mut node = vec![current, self.t(q)];
                    node.extend(self.binding(binding));
                    open = Some(node);
                    current = J::R("primary_expression", Vec::new());
                }
                Op::Postfix(p) if self.text(p) == "!" && open.is_some() && dependent(rest.peek()) => {
                    if let Some(node) = open.as_mut() {
                        node.push(r(self.src, "null_forgiving_operator", vec![self.t(p)]));
                    }
                }
                Op::Member(..) | Op::Invoke(_) | Op::Index(_) if open.is_some() => {
                    if let Some(node) = open.as_mut() {
                        node.push(r(self.src, "dependent_access", self.access(&op)));
                    }
                }
                _ => {
                    if let Some(node) = open.take() {
                        current = r(self.src, "primary_expression", node);
                    }
                    let mut node = vec![current];
                    node.extend(self.access(&op));
                    current = r(self.src, "primary_expression", node);
                }
            }
        }
        if let Some(node) = open.take() {
            current = r(self.src, "primary_expression", node);
        }
        current
    }

    /// The first access of a chain on `int`, `global::X` or `base`.
    fn chain_head(&self, base: Node, dot: Node, name: Node) -> J {
        let mut out = Vec::new();
        match base.kind() {
            "predefined_type" => out.push(r(self.src, "predefined_type", vec![self.t(base)])),
            "alias_qualified_name" => out.push(self.qualified_alias_member(base)),
            _ => out.push(self.t(base)),
        }
        out.push(self.t(dot));
        self.member_name_parts(name, &mut out);
        if base.kind() == "base" {
            return r(self.src, "primary_expression", vec![r(self.src, "base_access", out)]);
        }
        r(self.src, "primary_expression", out)
    }

    /// The tokens and nodes an access adds after its receiver.
    fn access(&self, op: &Op) -> Vec<J> {
        match *op {
            Op::Member(dot, name) => {
                let mut out = vec![self.t(dot)];
                self.member_name_parts(name, &mut out);
                out
            }
            Op::Invoke(list) => self.arguments(list),
            Op::Index(list) => self.bracket_arguments(list),
            Op::Postfix(p) if self.text(p) == "!" => {
                vec![r(self.src, "null_forgiving_operator", vec![self.t(p)])]
            }
            Op::Postfix(p) => vec![self.t(p)],
            Op::Conditional(..) => Vec::new(),
        }
    }

    /// `'.' identifier type_argument_list?` or `'[' argument_list ']'` after a `?`.
    fn binding(&self, n: Node) -> Vec<J> {
        if n.kind() == "member_binding_expression" {
            let parts = ch(n);
            let mut out = vec![self.t(parts[0])];
            self.member_name_parts(parts[1], &mut out);
            out
        } else {
            self.bracket_arguments(n)
        }
    }
}

// Arguments, tuples and object creation.
impl B<'_, '_> {
    /// `argument`: an optional name, then the value with its `in`, `ref` or `out`.
    pub(super) fn argument(&self, n: Node) -> J {
        let parts = ch(n);
        let mut out = Vec::new();
        let mut value = Vec::new();
        let mut i = 0;
        if field(n, "name").is_some() {
            out.push(r(self.src, "argument_name", vec![self.ident(parts[0]), self.t(parts[1])]));
            i = 2;
        }
        let mut reference = false;
        for &c in &parts[i..] {
            if matches!(c.kind(), "in" | "ref" | "out") {
                value.push(self.t(c));
                reference = true;
            } else if reference {
                value.push(r(self.src, "variable_reference", vec![self.expr_at(c, Lv::Expr)]));
            } else {
                value.push(self.expr_at(c, Lv::Expr));
            }
        }
        out.push(r(self.src, "argument_value", value));
        r(self.src, "argument", out)
    }

    pub(super) fn tuple_expression(&self, n: Node) -> J {
        let out = ch(n)
            .into_iter()
            .map(|c| {
                if c.kind() == "argument" {
                    let parts = ch(c);
                    let mut element = Vec::new();
                    let value = parts[parts.len() - 1];
                    if field(c, "name").is_some() {
                        element.push(self.ident(parts[0]));
                        element.push(self.t(parts[1]));
                    }
                    element.push(self.expr_at(value, Lv::Expr));
                    r(self.src, "tuple_element", element)
                } else {
                    self.t(c)
                }
            })
            .collect();
        r(self.src, "tuple_expression", out)
    }

    fn object_creation(&self, n: Node) -> J {
        let initializer = field(n, "initializer");
        let has_arguments = named(n).iter().any(|c| c.kind() == "argument_list");
        if !has_arguments
            && n.kind() == "object_creation_expression"
            && initializer.is_some_and(array_like)
        {
            // `new T { ... }` whose items read as expressions matches `array_creation_expression`,
            // which the grammar tries first.
            let out = ch(n)
                .into_iter()
                .map(|c| match c.kind() {
                    "new" => self.t(c),
                    "initializer_expression" => self.array_initializer(c),
                    _ => self.ty(c),
                })
                .collect();
            return r(self.src, "array_creation_expression", out);
        }
        let mut out = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "new" => out.push(self.t(c)),
                "argument_list" => out.extend(self.arguments(c)),
                "initializer_expression" => out.push(self.object_or_collection(c)),
                _ => out.push(self.ty(c)),
            }
        }
        r(self.src, "object_creation_expression", out)
    }

    /// `object_or_collection_initializer` of a braced initializer.
    pub(super) fn object_or_collection(&self, n: Node) -> J {
        let parts = ch(n);
        let elements: Vec<Node> = parts.iter().copied().filter(|c| is_value(*c)).collect();
        let object = elements.is_empty()
            || elements.iter().all(|e| {
                e.kind() == "assignment_expression"
                    && field(*e, "left").is_some_and(|l| {
                        matches!(l.kind(), "identifier" | "element_binding_expression")
                    })
            });
        let mut out = Vec::new();
        let mut list = Vec::new();
        for &c in &parts {
            match c.kind() {
                "{" => out.push(self.t(c)),
                "," if list.len() % 2 == 1 && !is_last_comma(&parts, c) => list.push(self.t(c)),
                "}" | "," => {
                    flush_initializer_list(self.src, object, &mut list, &mut out);
                    out.push(self.t(c));
                }
                _ if object => list.push(self.member_initializer(c)),
                _ => list.push(self.element_initializer(c)),
            }
        }
        let kind = if object { "object_initializer" } else { "collection_initializer" };
        r(self.src, "object_or_collection_initializer", vec![r(self.src, kind, out)])
    }

    fn element_initializer(&self, n: Node) -> J {
        if n.kind() == "initializer_expression" {
            let mut out = Vec::new();
            let mut list = Vec::new();
            for c in ch(n) {
                match c.kind() {
                    "{" => out.push(self.t(c)),
                    "}" => {
                        out.push(r(self.src, "expression_list", std::mem::take(&mut list)));
                        out.push(self.t(c));
                    }
                    "," => list.push(self.t(c)),
                    _ => list.push(self.expr_at(c, Lv::Expr)),
                }
            }
            return r(self.src, "element_initializer", out);
        }
        r(self.src, "element_initializer", vec![self.expr_at(n, Lv::NonAssign)])
    }

    /// `array_initializer` of a braced initializer.
    pub(super) fn array_initializer(&self, n: Node) -> J {
        let parts = ch(n);
        let mut out = Vec::new();
        let mut list = Vec::new();
        for &c in &parts {
            match c.kind() {
                "{" => out.push(self.t(c)),
                "}" => {
                    if !list.is_empty() {
                        out.push(r(self.src, "variable_initializer_list", std::mem::take(&mut list)));
                    }
                    out.push(self.t(c));
                }
                "," if is_last_comma(&parts, c) => {
                    out.push(r(self.src, "variable_initializer_list", std::mem::take(&mut list)));
                    out.push(self.t(c));
                }
                "," => list.push(self.t(c)),
                _ => list.push(r(self.src, "variable_initializer", vec![self.initializer(c)])),
            }
        }
        r(self.src, "array_initializer", out)
    }

    fn array_creation(&self, n: Node) -> J {
        let mut out = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "new" | "[" | "]" | "," => out.push(self.t(c)),
                "initializer_expression" => out.push(self.array_initializer(c)),
                "array_type" => self.sized_array_type(c, &mut out),
                _ => {}
            }
        }
        if n.kind() == "implicit_array_creation_expression" {
            let mut fixed = Vec::new();
            let mut rank = Vec::new();
            for j in out {
                if !matches!(&j, J::T(t) if matches!(t.kind.as_str(), "'['" | "']'" | "','")) {
                    fixed.push(j);
                    continue;
                }
                rank.push(j);
                if matches!(rank.last(), Some(J::T(t)) if t.kind == "']'") {
                    fixed.push(r(self.src, "rank_specifier", std::mem::take(&mut rank)));
                }
            }
            out = fixed;
        }
        r(self.src, "array_creation_expression", out)
    }

    /// The type of `new T[n]...`: the element type, then sizes or rank specifiers.
    fn sized_array_type(&self, n: Node, out: &mut Vec<J>) {
        let mut ranks = Vec::new();
        let mut element = n;
        while element.kind() == "array_type" {
            let parts = named(element);
            ranks.push(parts[1]);
            element = parts[0];
        }
        ranks.reverse();
        let sized = ranks
            .first()
            .is_some_and(|rank| named(*rank).iter().any(Node::is_named));
        if !sized {
            out.push(self.ty(n));
            return;
        }
        let (base, nullable) = if element.kind() == "nullable_type" {
            let parts = ch(element);
            (parts[0], Some(parts[1]))
        } else {
            (element, None)
        };
        out.push(self.non_array_type(base));
        if let Some(q) = nullable {
            out.push(r(self.src, "nullable_type_annotation", vec![self.t(q)]));
        }
        let first = ranks[0];
        let mut list = Vec::new();
        let parts = ch(first);
        out.push(self.t(parts[0]));
        for &c in &parts[1..parts.len() - 1] {
            if c.kind() == "," {
                list.push(self.t(c));
            } else {
                list.push(self.expr_at(c, Lv::Expr));
            }
        }
        out.push(r(self.src, "expression_list", list));
        out.push(self.t(parts[parts.len() - 1]));
        for rank in &ranks[1..] {
            out.push(self.rank_specifier(*rank));
        }
    }

    fn anonymous_object(&self, n: Node) -> J {
        let parts = ch(n);
        let mut init = Vec::new();
        let mut list = Vec::new();
        let mut i = 1;
        while i < parts.len() {
            let c = parts[i];
            match c.kind() {
                "{" => init.push(self.t(c)),
                "}" => {
                    if !list.is_empty() {
                        init.push(r(self.src, "member_declarator_list", std::mem::take(&mut list)));
                    }
                    init.push(self.t(c));
                }
                "," if is_last_comma(&parts, c) => {
                    init.push(r(self.src, "member_declarator_list", std::mem::take(&mut list)));
                    init.push(self.t(c));
                }
                "," => list.push(self.t(c)),
                "identifier" if parts.get(i + 1).is_some_and(|p| is_tok(*p, "=")) => {
                    list.push(r(self.src,
                        "member_declarator",
                        vec![self.ident(c), self.t(parts[i + 1]), self.expr_at(parts[i + 2], Lv::Expr)],
                    ));
                    i += 2;
                }
                _ => list.push(self.member_declarator(c)),
            }
            i += 1;
        }
        r(self.src,
            "anonymous_object_creation_expression",
            vec![self.t(parts[0]), r(self.src, "anonymous_object_initializer", init)],
        )
    }

    fn member_declarator(&self, n: Node) -> J {
        let primary = self.primary(n);
        let inner = match primary {
            J::R("primary_expression", mut children) if children.len() == 1 => {
                match children.remove(0) {
                    j @ J::R("simple_name" | "base_access", _) => j,
                    other => other,
                }
            }
            J::R("primary_expression", children)
                if children.len() >= NULL_CONDITIONAL_MIN_CHILDREN && matches!(children.get(1), Some(J::T(t)) if t.kind == "'?'") =>
            {
                r(self.src, "null_conditional_projection_initializer", children)
            }
            J::R("primary_expression", children) => r(self.src, "member_access", children),
            other => other,
        };
        r(self.src, "member_declarator", vec![inner])
    }
}

// typeof, default, collection and other keyword expressions.
impl B<'_, '_> {
    fn typeof_expression(&self, n: Node) -> J {
        let parts = ch(n);
        let ty = parts[2];
        let middle = if ty.kind() == "predefined_type" && self.text(ty) == "void" {
            self.t(ty)
        } else if is_unbound(ty) {
            self.unbound_type_name(ty)
        } else {
            self.ty(ty)
        };
        r(self.src,
            "typeof_expression",
            vec![self.t(parts[0]), self.t(parts[1]), middle, self.t(parts[3])],
        )
    }

    fn unbound_type_name(&self, n: Node) -> J {
        let mut out = Vec::new();
        self.unbound_segments(n, &mut out);
        r(self.src, "unbound_type_name", out)
    }

    fn unbound_segments(&self, n: Node, out: &mut Vec<J>) {
        match n.kind() {
            "qualified_name" => {
                for c in ch(n) {
                    if c.kind() == "." {
                        out.push(self.t(c));
                    } else {
                        self.unbound_segments(c, out);
                    }
                }
            }
            "generic_name" => {
                let parts = named(n);
                out.push(self.ident(parts[0]));
                let dims = ch(parts[1])
                    .into_iter()
                    .map(|c| {
                        if c.kind() == "," {
                            r(self.src, "comma", vec![self.t(c)])
                        } else {
                            self.t(c)
                        }
                    })
                    .collect();
                out.push(r(self.src, "generic_dimension_specifier", dims));
            }
            _ => out.push(self.ident(n)),
        }
    }

    fn default_expression(&self, n: Node) -> J {
        let parts = ch(n);
        let inner = if parts.len() == 1 {
            r(self.src, "default_literal", vec![self.t(parts[0])])
        } else {
            r(self.src,
                "explicitly_typed_default",
                vec![self.t(parts[0]), self.t(parts[1]), self.ty(parts[2]), self.t(parts[3])],
            )
        };
        r(self.src, "default_value_expression", vec![inner])
    }

    fn anonymous_method(&self, n: Node) -> J {
        let mut out = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "async" | "delegate" => out.push(self.t(c)),
                // `async` is the modifier node itself, `static` its child.
                "modifier" => out.push(self.t(ch(c).first().copied().unwrap_or(c))),
                "parameter_list" => out.push(self.explicit_signature(c)),
                "block" => out.push(self.block(c)),
                _ => {}
            }
        }
        r(self.src, "anonymous_method_expression", out)
    }

    fn stackalloc(&self, n: Node) -> J {
        // With an initializer the grammar reads the size as a `constant_expression`.
        let initialized = ch(n).iter().any(|c| c.kind() == "initializer_expression");
        let mut out = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "stackalloc" | "[" | "]" => out.push(self.t(c)),
                "array_type" => {
                    let parts = named(c);
                    out.push(r(self.src, "unmanaged_type", vec![self.ty(parts[0])]));
                    let rank = ch(parts[1]);
                    out.push(self.t(rank[0]));
                    if rank.len() > 2 {
                        let size = self.expr_at(rank[1], Lv::Expr);
                        out.push(if initialized { r(self.src, "constant_expression", vec![size]) } else { size });
                    }
                    out.push(self.t(rank[rank.len() - 1]));
                }
                "initializer_expression" => {
                    let mut init = Vec::new();
                    let mut list = Vec::new();
                    for p in ch(c) {
                        match p.kind() {
                            "{" => init.push(self.t(p)),
                            "}" => {
                                if !list.is_empty() {
                                    init.push(r(self.src,
                                        "stackalloc_initializer_element_list",
                                        std::mem::take(&mut list),
                                    ));
                                }
                                init.push(self.t(p));
                            }
                            "," => list.push(self.t(p)),
                            _ => list.push(r(self.src,
                                "stackalloc_element_initializer",
                                vec![self.expr_at(p, Lv::Expr)],
                            )),
                        }
                    }
                    out.push(r(self.src, "stackalloc_initializer", init));
                }
                _ => {}
            }
        }
        r(self.src, "stackalloc_expression", out)
    }

    fn collection(&self, n: Node) -> J {
        let out = ch(n)
            .into_iter()
            .map(|c| match c.kind() {
                "[" | "]" | "," => self.t(c),
                "spread_element" | "expression_element" | "collection_element" => self.collection_element(c),
                _ => r(self.src, "collection_element", vec![self.expr_at(c, Lv::Expr)]),
            })
            .collect();
        r(self.src, "collection_expression", out)
    }

    fn collection_element(&self, n: Node) -> J {
        let inner = named(n)[0];
        if matches!(inner.kind(), "expression_element" | "collection_element" | "spread_element") {
            return self.collection_element(inner);
        }
        if n.kind() == "spread_element" {
            let parts = ch(n);
            return r(self.src,
                "collection_element",
                vec![r(self.src, "spread_element", vec![self.t(parts[0]), self.expr_at(parts[1], Lv::Expr)])],
            );
        }
        r(self.src, "collection_element", vec![self.expr_at(inner, Lv::Expr)])
    }

    fn ref_keyword_expression(&self, n: Node) -> J {
        let kind = match n.kind() {
            "makeref_expression" => "makeref_expression",
            "reftype_expression" => "reftype_expression",
            _ => "refvalue_expression",
        };
        let out = ch(n)
            .into_iter()
            .map(|c| {
                if !is_value(c) {
                    self.t(c)
                } else if field(n, "type").is_some_and(|t| t.id() == c.id()) {
                    self.ty(c)
                } else {
                    self.expr_at(c, Lv::Expr)
                }
            })
            .collect();
        r(self.src, kind, out)
    }
}

/// Collects the accesses of a chain from the outermost in, and returns its innermost receiver.
pub(super) fn unroll<'t>(n: Node<'t>, ops: &mut Vec<Op<'t>>) -> Node<'t> {
    let parts = ch(n);
    match n.kind() {
        "member_access_expression" => {
            let receiver = field(n, "expression").unwrap_or(parts[0]);
            let name = field(n, "name").unwrap_or(parts[parts.len() - 1]);
            ops.push(Op::Member(parts[1], name));
            unroll(receiver, ops)
        }
        "invocation_expression" => {
            ops.push(Op::Invoke(field(n, "arguments").unwrap_or(parts[1])));
            unroll(field(n, "function").unwrap_or(parts[0]), ops)
        }
        "element_access_expression" => {
            ops.push(Op::Index(field(n, "subscript").unwrap_or(parts[1])));
            unroll(field(n, "expression").unwrap_or(parts[0]), ops)
        }
        "conditional_access_expression" => {
            let binding = parts[parts.len() - 1];
            ops.push(Op::Conditional(parts[1], binding));
            unroll(field(n, "condition").unwrap_or(parts[0]), ops)
        }
        "postfix_unary_expression" => {
            ops.push(Op::Postfix(parts[1]));
            unroll(parts[0], ops)
        }
        _ => n,
    }
}

fn dependent(op: Option<&Op>) -> bool {
    matches!(op, Some(Op::Member(..) | Op::Invoke(_) | Op::Index(_)))
}

/// Closes the pending list of a braced initializer as a node of its own.
fn flush_initializer_list(src: &Src, object: bool, list: &mut Vec<J>, out: &mut Vec<J>) {
    if list.is_empty() {
        return;
    }
    let kind = if object {
        "member_initializer_list"
    } else {
        "element_initializer_list"
    };
    out.push(r(src, kind, std::mem::take(list)));
}

fn is_last_comma(parts: &[Node], comma: Node) -> bool {
    parts
        .iter()
        .position(|p| p.id() == comma.id())
        .is_some_and(|i| parts.get(i + 1).is_some_and(|n| n.kind() == "}"))
}

fn is_unbound(n: Node) -> bool {
    match n.kind() {
        "generic_name" => named(n)
            .get(1)
            .is_some_and(|args| named(*args).is_empty()),
        "qualified_name" => ch(n).into_iter().any(is_unbound),
        _ => false,
    }
}

/// Whether every item of a braced initializer reads as a `variable_initializer`.
fn array_like(n: Node) -> bool {
    named(n).into_iter().all(|item| match item.kind() {
        "initializer_expression" => array_like(item),
        "assignment_expression" => {
            field(item, "right").is_none_or(|v| v.kind() != "initializer_expression")
        }
        _ => true,
    })
}
