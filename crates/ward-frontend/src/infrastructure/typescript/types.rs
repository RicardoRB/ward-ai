//! TypeScript types: `type_`, the union and intersection levels and `primaryType`. Unions and the
//! postfix `[]` are parsed again with the precedence of `TypeScriptParser.g4`, where `|` binds
//! tighter than `&` and `keyof T[]` is `(keyof T)[]`.

use crate::infrastructure::source::Src;
use super::builder::{B, ch, field, named};
use super::node::{J, SPLICE, r};
use std::collections::VecDeque;
use tree_sitter::Node;

/// One element of a flattened type.
enum T {
    /// The children of a complete `primaryType`.
    Atom(Vec<J>),
    /// `keyof`: its operand binds tighter than `[]`.
    KeyOf(J),
    /// `readonly`: `readonlyType` reads a whole `primaryType` after it.
    Readonly(J),
    /// `'[' primaryType? ']'` after a primary type.
    Array(Vec<J>),
    Union(J),
    Intersection(J),
}

const KEYOF_PREC: u32 = 91;
const ARRAY_PREC: u32 = 87;
const UNION_PREC: u32 = 99;
const INTERSECTION_PREC: u32 = 98;

fn primary(src: &Src, children: Vec<J>) -> J {
    r(src, "primaryType", children)
}

impl B<'_, '_> {
    /// `typeAnnotation`: `':' type_`.
    pub(super) fn type_annotation(&self, n: Node) -> J {
        let parts = ch(n);
        let mut children = Vec::new();
        for c in &parts {
            match c.kind() {
                ":" => children.push(self.lit(*c)),
                "?:" => {
                    let s = c.start_byte();
                    children.push(self.tk("':'", s + 1, s + 2));
                }
                "asserts" => {
                    let mut items = VecDeque::new();
                    let atom = self.asserts(*c, &mut items);
                    items.push_front(T::Atom(atom));
                    children.push(r(self.src, "type_", vec![self.climb_union(&mut items, 0)]));
                }
                "type_predicate" => children.push(self.predicate_type(*c)),
                _ if c.is_named() => children.push(self.type_(*c)),
                _ => {}
            }
        }
        r(self.src, "typeAnnotation", children)
    }

    /// `type_`.
    pub(super) fn type_(&self, n: Node) -> J {
        match n.kind() {
            "conditional_type" => r(self.src, "type_", vec![self.conditional_type(n)]),
            "function_type" => r(self.src, "type_", vec![self.function_type(n)]),
            "constructor_type" => r(self.src, "type_", vec![self.constructor_type(n)]),
            "type_predicate" => self.predicate_type(n),
            _ => {
                let mut children = Vec::new();
                // A leading `|` or `&` sits before the union; tree-sitter keeps it in the
                // leftmost nested union.
                let mut first = n;
                while first.kind() == "union_type" || first.kind() == "intersection_type" {
                    match ch(first).first() {
                        Some(c) if !c.is_named() => {
                            children.push(self.lit(*c));
                            break;
                        }
                        Some(c) => first = *c,
                        None => break,
                    }
                }
                children.push(self.uoip(n));
                r(self.src, "type_", children)
            }
        }
    }

    fn predicate_type(&self, n: Node) -> J {
        let mut items = VecDeque::new();
        let atom = self.predicate(n, &mut items);
        items.push_front(T::Atom(atom));
        let inner = self.climb_union(&mut items, 0);
        r(self.src, "type_", vec![inner])
    }

    /// `x is T` as `RedefinitionOfType`; what follows its `primaryType` goes to `rest`.
    fn predicate(&self, n: Node, rest: &mut VecDeque<T>) -> Vec<J> {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "is" => children.push(self.lit(c)),
                "this" => children.push(self.lit(c)),
                _ if field(n, "name") == Some(c) => {
                    let name = self.src.text(c);
                    if name == "this" || name == "module" {
                        children.push(self.t(c));
                    } else {
                        children.push(r(self.src,
                            "typeReference",
                            vec![r(self.src, "typeName", vec![self.identifier(c)])],
                        ));
                    }
                }
                _ if field(n, "type") == Some(c) => children.extend(self.predicate_target(c, rest)),
                _ => {}
            }
        }
        children
    }

    /// The `('|' | '&')? primaryType` after `is`; the rest of a union goes to `rest`.
    fn predicate_target(&self, n: Node, rest: &mut VecDeque<T>) -> Vec<J> {
        let mut v = Vec::new();
        let mut first = n;
        while matches!(first.kind(), "union_type" | "intersection_type") {
            match first.child(0) {
                Some(c) if !c.is_named() => {
                    v.push(self.lit(c));
                    break;
                }
                Some(c) => first = c,
                None => break,
            }
        }
        let mut items = VecDeque::new();
        self.flat_type(n, &mut items);
        v.push(self.climb_primary(&mut items, 0));
        rest.extend(items);
        v
    }

    /// `asserts x` or `asserts x is T` as `AssertsPrimType`.
    fn asserts(&self, n: Node, rest: &mut VecDeque<T>) -> Vec<J> {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "asserts" => children.push(self.lit(c)),
                "type_predicate" => {
                    for p in ch(c) {
                        match p.kind() {
                            "is" => children.push(self.lit(p)),
                            _ if field(c, "name") == Some(p) => {
                                children.push(self.assert_subject(p))
                            }
                            _ if field(c, "type") == Some(p) => {
                                children.extend(self.predicate_target(p, rest));
                            }
                            _ => {}
                        }
                    }
                }
                _ if c.is_named() => children.push(self.assert_subject(c)),
                _ => {}
            }
        }
        children
    }

    fn assert_subject(&self, n: Node) -> J {
        if self.src.text(n) == "this" {
            self.tk("'this'", n.start_byte(), n.end_byte())
        } else {
            r(self.src,
                "typeReference",
                vec![r(self.src, "typeName", vec![self.identifier(n)])],
            )
        }
    }

    /// `unionOrIntersectionOrPrimaryType`.
    fn uoip(&self, n: Node) -> J {
        let mut items = VecDeque::new();
        self.flat_type(n, &mut items);
        self.climb_union(&mut items, 0)
    }

    /// A `primaryType` alone, as the operand of `is`, `keyof` or an index.
    pub(super) fn primary_type(&self, n: Node) -> J {
        let mut items = VecDeque::new();
        self.flat_type(n, &mut items);
        self.climb_primary(&mut items, 0)
    }

    fn climb_union(&self, items: &mut VecDeque<T>, min: u32) -> J {
        let mut left = r(self.src,
            "unionOrIntersectionOrPrimaryType",
            vec![self.climb_primary(items, 0)],
        );
        loop {
            let prec = match items.front() {
                Some(T::Union(_)) => UNION_PREC,
                Some(T::Intersection(_)) => INTERSECTION_PREC,
                _ => break,
            };
            if prec < min {
                break;
            }
            let op = match items.pop_front() {
                Some(T::Union(j) | T::Intersection(j)) => j,
                _ => break,
            };
            let right = self.climb_union(items, prec + 1);
            left = r(self.src, "unionOrIntersectionOrPrimaryType", vec![left, op, right]);
        }
        left
    }

    fn climb_primary(&self, items: &mut VecDeque<T>, min: u32) -> J {
        let mut left = match items.pop_front() {
            Some(T::Atom(children)) => primary(self.src, children),
            Some(T::KeyOf(tok)) => primary(self.src, vec![tok, self.climb_primary(items, KEYOF_PREC)]),
            Some(T::Readonly(tok)) => primary(self.src, vec![r(self.src,
                "readonlyType",
                vec![tok, self.climb_primary(items, 0)],
            )]),
            _ => primary(self.src, Vec::new()),
        };
        while matches!(items.front(), Some(T::Array(_))) && ARRAY_PREC >= min {
            if let Some(T::Array(tokens)) = items.pop_front() {
                let mut children = vec![left];
                children.extend(tokens);
                left = primary(self.src, children);
            }
        }
        left
    }

    fn flat_type(&self, n: Node, out: &mut VecDeque<T>) {
        match n.kind() {
            "union_type" | "intersection_type" => self.flat_operator_type(n, out),
            "array_type" => {
                let parts = ch(n);
                self.flat_type(parts[0], out);
                out.push_back(T::Array(parts[1..].iter().map(|c| self.lit(*c)).collect()));
            }
            "lookup_type" => {
                let parts = ch(n);
                self.flat_type(parts[0], out);
                let tokens = parts[1..]
                    .iter()
                    .map(|c| if c.is_named() { self.primary_type(*c) } else { self.lit(*c) })
                    .collect();
                out.push_back(T::Array(tokens));
            }
            "index_type_query" => {
                let parts = ch(n);
                out.push_back(T::KeyOf(self.lit(parts[0])));
                if let Some(t) = parts.get(1) {
                    self.flat_type(*t, out);
                }
            }
            "readonly_type" => {
                let parts = ch(n);
                out.push_back(T::Readonly(self.lit(parts[0])));
                if let Some(t) = parts.get(1) {
                    self.flat_type(*t, out);
                }
            }
            _ => out.push_back(T::Atom(self.primary_children(n))),
        }
    }

    /// A union or an intersection: its operands and the operators between them.
    fn flat_operator_type(&self, n: Node, out: &mut VecDeque<T>) {
        let union = n.kind() == "union_type";
        let parts = ch(n);
        let leading = parts.first().is_some_and(|c| !c.is_named());
        for (i, c) in parts.iter().enumerate() {
            if c.is_named() {
                self.flat_type(*c, out);
            } else if i != 0 || !leading {
                let tok = self.lit(*c);
                out.push_back(if union { T::Union(tok) } else { T::Intersection(tok) });
            }
        }
    }

    /// The children of a `primaryType` that no operator reaches into.
    fn primary_children(&self, n: Node) -> Vec<J> {
        match n.kind() {
            "parenthesized_type" => {
                let parts = ch(n);
                let mut v = Vec::new();
                for c in parts {
                    if c.is_named() {
                        v.push(self.type_(c));
                    } else {
                        v.push(self.lit(c));
                    }
                }
                v
            }
            "predefined_type" => self.predefined(n),
            "literal_type" => self.literal_type(n),
            "this_type" => vec![self.tk("'this'", n.start_byte(), n.end_byte())],
            "generic_type" if self.masked_import(n) => vec![self.import_type(n)],
            "type_identifier" | "nested_type_identifier" | "generic_type" | "identifier" => {
                vec![self.type_reference(n)]
            }
            "object_type" => vec![self.object_type(n)],
            "tuple_type" => self.tuple(n),
            "type_query" => vec![self.type_query(n)],
            "template_literal_type" => vec![self.template_type(n)],
            "infer_type" => vec![self.infer_type(n)],
            "type_predicate" => self.predicate(n, &mut VecDeque::new()),
            "asserts" => self.asserts(n, &mut VecDeque::new()),
            "function_type" | "constructor_type" | "conditional_type" => {
                // Only reachable inside parentheses in valid code; keep the whole type.
                vec![self.type_(n)]
            }
            _ if n.kind() == "member_expression" || n.kind() == "call_expression" => {
                vec![self.import_type(n)]
            }
            _ => vec![self.t(n)],
        }
    }

    fn predefined(&self, n: Node) -> Vec<J> {
        let text = self.src.text(n);
        if text.starts_with("unique") {
            // `unique symbol`: two tokens.
            let s = n.start_byte();
            let sym = s + text.rfind("symbol").unwrap_or(0);
            return vec![r(self.src,
                "predefinedType",
                vec![
                    self.tk("'unique'", s, s + 6),
                    self.tk("'symbol'", sym, n.end_byte()),
                ],
            )];
        }
        let kind = self.word_kind(text);
        if kind == "Identifier" || matches!(text, "unknown" | "bigint") {
            // Not a token of its own: a type reference.
            return vec![r(self.src,
                "typeReference",
                vec![r(self.src,
                    "typeName",
                    vec![r(self.src,
                        "identifier",
                        vec![self.tk(&kind, n.start_byte(), n.end_byte())],
                    )],
                )],
            )];
        }
        vec![r(self.src,
            "predefinedType",
            vec![self.tk(&kind, n.start_byte(), n.end_byte())],
        )]
    }

    fn literal_type(&self, n: Node) -> Vec<J> {
        let Some(inner) = named(n).into_iter().next() else {
            return vec![r(self.src, "predefinedType", vec![self.t(n)])];
        };
        let tokens = match inner.kind() {
            "unary_expression" => {
                let parts = ch(inner);
                vec![self.lit(parts[0]), self.t(parts[1])]
            }
            "undefined" => vec![self.tk("'undefined'", inner.start_byte(), inner.end_byte())],
            "null" => vec![self.tk("'null'", inner.start_byte(), inner.end_byte())],
            _ => vec![self.t(inner)],
        };
        vec![r(self.src, "predefinedType", tokens)]
    }

    /// `typeReference`: `typeName typeGeneric?`.
    pub(super) fn type_reference(&self, n: Node) -> J {
        let (name, args) = if n.kind() == "generic_type" {
            (field(n, "name").unwrap_or(n), field(n, "type_arguments"))
        } else {
            (n, None)
        };
        let mut children = vec![self.type_name(name)];
        if let Some(a) = args {
            children.push(self.type_generic(a));
        }
        r(self.src, "typeReference", children)
    }

    /// `typeName`: an identifier, or a `namespaceName` when dotted.
    fn type_name(&self, n: Node) -> J {
        if n.kind() == "nested_type_identifier" || n.kind() == "member_expression" {
            r(self.src, "typeName", vec![self.namespace_name(n)])
        } else {
            r(self.src, "typeName", vec![self.identifier(n)])
        }
    }

    /// `namespaceName`: `identifier ('.'+ identifier)*`.
    pub(super) fn namespace_name(&self, n: Node) -> J {
        let mut children = Vec::new();
        self.dotted(n, &mut children);
        r(self.src, "namespaceName", children)
    }

    fn dotted(&self, n: Node, out: &mut Vec<J>) {
        match n.kind() {
            "nested_type_identifier" | "member_expression" | "nested_identifier" => {
                for c in ch(n) {
                    if c.kind() == "." {
                        out.push(self.lit(c));
                    } else {
                        self.dotted(c, out);
                    }
                }
            }
            _ => out.push(self.identifier(n)),
        }
    }

    /// `typeGeneric`: `'<' typeArgumentList typeGeneric? '>'`.
    pub(super) fn type_generic(&self, n: Node) -> J {
        let parts = ch(n);
        let mut children = Vec::new();
        let mut list = Vec::new();
        for c in &parts {
            match c.kind() {
                "<" => children.push(self.lit(*c)),
                ">" => {
                    children.push(r(self.src, "typeArgumentList", std::mem::take(&mut list)));
                    children.push(self.lit(*c));
                }
                "," => list.push(self.lit(*c)),
                _ => list.push(r(self.src, "typeArgument", vec![self.type_(*c)])),
            }
        }
        r(self.src, "typeGeneric", children)
    }

    /// `typeArguments`: `'<' typeArgumentList? '>'`.
    pub(super) fn type_arguments(&self, n: Node) -> J {
        let parts = ch(n);
        let mut children = Vec::new();
        let mut list = Vec::new();
        for c in &parts {
            match c.kind() {
                "<" => children.push(self.lit(*c)),
                ">" => {
                    if !list.is_empty() {
                        children.push(r(self.src, "typeArgumentList", std::mem::take(&mut list)));
                    }
                    children.push(self.lit(*c));
                }
                "," => list.push(self.lit(*c)),
                _ => list.push(r(self.src, "typeArgument", vec![self.type_(*c)])),
            }
        }
        r(self.src, "typeArguments", children)
    }

    /// `typeParameters`: `'<' typeParameterList? '>'`.
    pub(super) fn type_parameters(&self, n: Node) -> J {
        let parts = ch(n);
        let mut children = Vec::new();
        let mut list = Vec::new();
        for c in &parts {
            match c.kind() {
                "<" => children.push(self.lit(*c)),
                ">" => {
                    if !list.is_empty() {
                        children.push(r(self.src, "typeParameterList", std::mem::take(&mut list)));
                    }
                    children.push(self.lit(*c));
                }
                "," => list.push(self.lit(*c)),
                // The conjured name of `<>`.
                _ if c.child(0).is_some_and(|name| name.is_missing()) => {}
                _ => list.push(self.type_parameter(*c)),
            }
        }
        r(self.src, "typeParameters", children)
    }

    fn type_parameter(&self, n: Node) -> J {
        let mut children = self.masked_variance(n);
        for c in ch(n) {
            match c.kind() {
                "const" => children.push(r(self.src,
                    "typeParameterModifier",
                    vec![r(self.src, "constModifier", vec![self.lit(c)])],
                )),
                "in" | "out" => children.push(r(self.src,
                    "typeParameterModifier",
                    vec![r(self.src, "varianceModifier", vec![self.lit(c)])],
                )),
                "constraint" => children.push(self.constraint(c)),
                "default_type" => {
                    let parts = ch(c);
                    children.push(self.lit(parts[0]));
                    if let Some(t) = parts.get(1) {
                        children.push(r(self.src, "typeArgument", vec![self.type_(*t)]));
                    }
                }
                _ if field(n, "name") == Some(c) => children.push(self.identifier(c)),
                _ => {}
            }
        }
        r(self.src, "typeParameter", children)
    }

    /// The `varianceModifier`s of `n` that the parser read as spaces (see `mask_variance_modifiers`):
    /// the `in` and `out` words between the `<` or `,` before `n` and its name.
    fn masked_variance(&self, n: Node) -> Vec<J> {
        let Some(from) = n.prev_sibling().map(|p| p.end_byte()) else {
            return Vec::new();
        };
        let start = n.start_byte();
        let Some(gap) = self.src.text.get(from..start) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        let mut at = 0;
        while at < gap.len() {
            let rest = &gap[at..];
            if let Some(body) = rest.strip_prefix("/*") {
                at += 2 + body.find("*/").map_or(body.len(), |end| end + 2);
                continue;
            }
            let len = rest.find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$')).unwrap_or(rest.len());
            let name = &rest[..len];
            if matches!(name, "in" | "out") {
                let token = self.tk(&format!("'{name}'"), from + at, from + at + len);
                found.push(r(self.src, "typeParameterModifier", vec![r(self.src, "varianceModifier", vec![token])]));
            }
            at += len.max(rest.chars().next().map_or(1, char::len_utf8));
        }
        found
    }

    /// `constraint`: `'extends' type_`.
    fn constraint(&self, n: Node) -> J {
        let parts = ch(n);
        let mut children = vec![self.lit(parts[0])];
        if let Some(t) = parts.get(1) {
            children.push(self.type_(*t));
        }
        r(self.src, "constraint", children)
    }

    fn conditional_type(&self, n: Node) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "extends" | "?" | ":" => children.push(self.lit(c)),
                _ if field(n, "left") == Some(c) => children.push(self.uoip(c)),
                _ if field(n, "right") == Some(c) => match c.kind() {
                    "function_type" => children.push(self.function_type(c)),
                    "constructor_type" => children.push(self.constructor_type(c)),
                    _ => children.push(self.uoip(c)),
                },
                _ if c.is_named() => children.push(self.type_(c)),
                _ => {}
            }
        }
        r(self.src, "conditionalType", children)
    }

    /// `functionType`: `typeParameters? '(' parameterList? ')' '=>' type_`.
    fn function_type(&self, n: Node) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "=>" => children.push(self.lit(c)),
                "type_parameters" => children.push(self.type_parameters(c)),
                "formal_parameters" => children.extend(self.call_parameters(c)),
                "type_predicate" => children.push(self.predicate_type(c)),
                "asserts" => {
                    let mut items = VecDeque::new();
                    let atom = self.asserts(c, &mut items);
                    items.push_front(T::Atom(atom));
                    children.push(r(self.src, "type_", vec![self.climb_union(&mut items, 0)]));
                }
                _ if c.is_named() => children.push(self.type_(c)),
                _ => {}
            }
        }
        r(self.src, "functionType", children)
    }

    fn constructor_type(&self, n: Node) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "new" | "=>" | "abstract" => children.push(self.lit(c)),
                "type_parameters" => children.push(self.type_parameters(c)),
                "formal_parameters" => children.extend(self.call_parameters(c)),
                _ if c.is_named() => children.push(self.type_(c)),
                _ => {}
            }
        }
        r(self.src, "constructorType", children)
    }

    /// `'[' tupleElementTypes? ']'` as the children of `TuplePrimType`.
    fn tuple(&self, n: Node) -> Vec<J> {
        let parts = ch(n);
        let mut children = vec![self.lit(parts[0])];
        let mut list = Vec::new();
        for c in &parts[1..parts.len() - 1] {
            if c.kind() == "," {
                list.push(self.lit(*c));
            } else {
                list.push(self.tuple_element(*c));
            }
        }
        if !list.is_empty() {
            children.push(r(self.src, "tupleElementTypes", list));
        }
        children.push(self.lit(parts[parts.len() - 1]));
        children
    }

    /// `tupleElementType`: `Ellipsis? (identifier '?'? ':')? type_ '?'?`.
    /// A tuple element with a name: `name?: T`, `...rest: T[]`.
    fn named_tuple_element(&self, n: Node, children: &mut Vec<J>) {
        if let Some(name) = field(n, "name").or_else(|| field(n, "pattern")) {
            if name.kind() == "rest_pattern" {
                let parts = ch(name);
                children.push(self.lit(parts[0]));
                children.extend(parts.get(1).map(|id| self.identifier(*id)));
            } else {
                children.push(self.identifier(name));
            }
        }
        for c in ch(n) {
            match c.kind() {
                "?" => children.push(self.lit(c)),
                "type_annotation" => {
                    for p in ch(c).into_iter().filter(|p| p.is_named()) {
                        children.push(self.lit_colon(c));
                        children.push(self.type_(p));
                    }
                }
                _ => {}
            }
        }
    }

    fn tuple_element(&self, n: Node) -> J {
        let mut children = Vec::new();
        match n.kind() {
            "optional_parameter" | "required_parameter" => self.named_tuple_element(n, &mut children),
            "optional_type" => {
                let parts = ch(n);
                children.push(self.type_(parts[0]));
                children.push(self.lit(parts[1]));
            }
            "rest_type" => {
                let parts = ch(n);
                children.push(self.lit(parts[0]));
                if let Some(t) = parts.get(1) {
                    children.push(self.type_(*t));
                }
            }
            _ => children.push(self.type_(n)),
        }
        r(self.src, "tupleElementType", children)
    }

    fn lit_colon(&self, annotation: Node) -> J {
        let first = ch(annotation)[0];
        self.lit(first)
    }

    /// `typeQuery`: `'typeof' (importType | typeQueryExpression)`.
    fn type_query(&self, n: Node) -> J {
        let parts = ch(n);
        let mut children = vec![self.lit(parts[0])];
        if let Some(e) = parts.get(1) {
            if e.kind() == "identifier" || e.kind() == "this" {
                children.push(r(self.src, "typeQueryExpression", vec![self.identifier(*e)]));
            } else if e.kind() == "call_expression" || self.src.text(*e).starts_with("import") {
                children.push(self.import_type(*e));
            } else if e.kind() == "instantiation_expression" {
                // `typeof f<typeof x>`: the name, then its type arguments.
                let inner = ch(*e);
                let mut names = Vec::new();
                self.query_names(inner[0], &mut names);
                children.push(r(self.src, "typeQueryExpression", names));
                if let Some(args) = field(*e, "type_arguments").or_else(|| inner.get(1).copied()) {
                    children.push(self.type_generic(args));
                }
            } else {
                let mut names = Vec::new();
                self.query_names(*e, &mut names);
                children.push(r(self.src, "typeQueryExpression", names));
            }
        }
        r(self.src, "typeQuery", children)
    }

    fn query_names(&self, n: Node, out: &mut Vec<J>) {
        if n.kind() == "member_expression" || n.kind() == "nested_identifier" {
            for c in ch(n) {
                if c.kind() == "." {
                    out.push(self.lit(c));
                } else if c.kind() == "member_expression" || c.kind() == "nested_identifier" {
                    self.query_names(c, out);
                } else {
                    out.push(self.identifier_name(c));
                }
            }
        } else {
            out.push(self.identifier_name(n));
        }
    }

    /// `importType`: `Import '(' StringLiteral ')' ('.' identifierName)* typeGeneric?`.
    fn import_type(&self, n: Node) -> J {
        let mut children = Vec::new();
        self.import_type_parts(n, &mut children);
        r(self.src, "importType", children)
    }

    fn import_type_parts(&self, n: Node, out: &mut Vec<J>) {
        match n.kind() {
            "member_expression" => self.import_member_parts(n, out),
            "nested_type_identifier" | "nested_identifier" => self.import_nested_parts(n, out),
            "call_expression" => self.import_call_parts(n, out),
            "generic_type" => {
                if let Some(name) = field(n, "name") {
                    self.import_type_parts(name, out);
                }
                if let Some(a) = field(n, "type_arguments") {
                    out.push(self.type_generic(a));
                }
            }
            _ => {
                for c in ch(n) {
                    if c.is_named() {
                        self.import_type_parts(c, out);
                    } else {
                        out.push(self.lit(c));
                    }
                }
            }
        }
    }

    fn import_member_parts(&self, n: Node, out: &mut Vec<J>) {
        for c in ch(n) {
            if c.kind() == "." {
                out.push(self.lit(c));
            } else if field(n, "object") == Some(c) {
                self.import_type_parts(c, out);
            } else {
                out.push(self.identifier_name(c));
            }
        }
    }

    fn import_call_parts(&self, n: Node, out: &mut Vec<J>) {
        out.push(self.tk("'import'", n.start_byte(), n.start_byte() + 6));
        if let Some(args) = field(n, "arguments") {
            out.extend(ch(args).into_iter().map(|c| if c.is_named() { self.t(c) } else { self.lit(c) }));
        }
    }

    fn import_nested_parts(&self, n: Node, out: &mut Vec<J>) {
        for c in ch(n) {
            if c.kind() == "." {
                out.push(self.lit(c));
            } else if c.child_count() == 0 && self.masked_import(c) {
                self.masked_import_type(c, out);
            } else if c.kind().starts_with("nested_") {
                self.import_type_parts(c, out);
            } else {
                out.push(self.identifier_name(c));
            }
        }
    }

    /// Whether `n` starts with an `import(` that the parse text hid behind a name (see
    /// `mask_generic_import_type`): tree-sitter read it as a type name, the source has the call.
    fn masked_import(&self, n: Node) -> bool {
        let text = self.src.text(n);
        text.strip_prefix("import").is_some_and(|rest| rest.trim_start_matches(' ').starts_with('('))
    }

    /// The `'import' '(' StringLiteral ')'` of a name that hides `import("m")`, read from the source.
    fn masked_import_type(&self, n: Node, out: &mut Vec<J>) {
        let (start, end) = (n.start_byte(), n.end_byte());
        let text = self.src.text(n);
        let open = start + text.find('(').unwrap_or(0);
        let close = start + text.rfind(')').unwrap_or(text.len() - 1);
        let inside = &self.src.text[open + 1..close];
        let string_start = open + 1 + (inside.len() - inside.trim_start().len());
        let string_end = close - (inside.len() - inside.trim_end().len());
        out.push(self.tk("'import'", start, start + "import".len()));
        out.push(self.tk("'('", open, open + 1));
        out.push(self.tk("StringLiteral", string_start, string_end));
        out.push(self.tk("')'", close, end.min(close + 1)));
    }

    /// `templateStringType`.
    fn template_type(&self, n: Node) -> J {
        let mut children = Vec::new();
        let mut pos = n.start_byte();
        for c in ch(n) {
            if c.kind() == "template_type" {
                self.template_type_text(pos, c.start_byte(), &mut children);
                let mut atom = vec![self.tk(
                    "TemplateStringStartExpression",
                    c.start_byte(),
                    c.start_byte() + 2,
                )];
                if let Some(t) = named(c).first() {
                    atom.push(self.type_(*t));
                }
                atom.push(self.tk("TemplateCloseBrace", c.end_byte() - 1, c.end_byte()));
                children.push(r(self.src, "templateStringTypeAtom", atom));
                pos = c.end_byte();
            }
        }
        self.template_type_text(pos, n.end_byte(), &mut children);
        r(self.src, "templateStringType", children)
    }

    fn template_type_text(&self, s: usize, e: usize, out: &mut Vec<J>) {
        let text = &self.src.text[s..e];
        let mut chars = text.char_indices().peekable();
        while let Some((i, c)) = chars.next() {
            let at = s + i;
            if c == '`' {
                out.push(self.tk("BackTick", at, at + 1));
            } else if c == '\\' {
                let next = chars.next().map_or(at + 1, |(j, d)| s + j + d.len_utf8());
                out.push(r(self.src,
                    "templateStringTypeAtom",
                    vec![self.tk("TemplateStringEscapeAtom", at, next)],
                ));
            } else {
                out.push(r(self.src,
                    "templateStringTypeAtom",
                    vec![self.tk("TemplateStringAtom", at, at + c.len_utf8())],
                ));
            }
        }
    }

    fn infer_type(&self, n: Node) -> J {
        let mut children = Vec::new();
        let parts = ch(n);
        let mut i = 0;
        while i < parts.len() {
            let c = parts[i];
            match c.kind() {
                "infer" => children.push(self.lit(c)),
                "extends" => {
                    let mut constraint = vec![self.lit(c)];
                    if let Some(t) = parts.get(i + 1) {
                        constraint.push(self.type_(*t));
                        i += 1;
                    }
                    children.push(r(self.src, "constraint", constraint));
                }
                _ if c.is_named() => children.push(self.identifier(c)),
                _ => {}
            }
            i += 1;
        }
        r(self.src, "inferType", children)
    }

    /// `objectType` or `mappedType`.
    pub(super) fn object_type(&self, n: Node) -> J {
        let parts = ch(n);
        if let Some(mapped) = parts.iter().find(|c| {
            c.kind() == "index_signature"
                && ch(**c).iter().any(|x| x.kind() == "mapped_type_clause")
        }) {
            return self.mapped_type(n, *mapped);
        }
        let mut children = vec![self.lit(parts[0])];
        let inner = &parts[1..parts.len().saturating_sub(1)];
        if !inner.is_empty() {
            let mut list = Vec::new();
            let mut trailing = None;
            for (i, c) in inner.iter().enumerate() {
                // A `;` over blanks is one `separate_generic_signature` put in the parse text.
                if c.kind() == ";" && !self.is_semicolon(*c) {
                    continue;
                }
                if matches!(c.kind(), ";" | ",") {
                    if i == inner.len() - 1 {
                        trailing = Some(self.lit(*c));
                    } else {
                        list.push(self.lit(*c));
                    }
                } else {
                    list.push(self.type_member(*c));
                }
            }
            let mut body = vec![r(self.src, "typeMemberList", list)];
            body.extend(trailing);
            children.push(r(self.src, "typeBody", body));
        }
        children.push(self.lit(parts[parts.len() - 1]));
        r(self.src, "objectType", children)
    }

    fn mapped_type(&self, n: Node, sig: Node) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "{" | "}" | ";" | "," => children.push(self.lit(c)),
                _ if c.id() == sig.id() => children.extend(self.mapped_parts(c)),
                _ => {}
            }
        }
        r(self.src, "mappedType", children)
    }

    fn mapped_parts(&self, sig: Node) -> Vec<J> {
        let mut out = Vec::new();
        let parts = ch(sig);
        let mut modifier = Vec::new();
        for c in &parts {
            match c.kind() {
                "+" | "-" | "readonly" if !out.iter().any(|_: &J| true) => {
                    modifier.push(self.lit(*c))
                }
                "[" => {
                    if !modifier.is_empty() {
                        out.push(r(self.src, "mappedTypeModifier", std::mem::take(&mut modifier)));
                    }
                    out.push(self.lit(*c));
                }
                "]" => out.push(self.lit(*c)),
                "mapped_type_clause" => self.mapped_clause(*c, &mut out),
                "opting_type_annotation" | "omitting_type_annotation" | "adding_type_annotation" => {
                    self.mapped_optional(*c, &mut out);
                }
                "type_annotation" => out.push(self.type_annotation(*c)),
                "?" => out.push(r(self.src, "mappedTypeOptional", vec![self.lit(*c)])),
                _ => {}
            }
        }
        out
    }

    fn mapped_clause(&self, c: Node, out: &mut Vec<J>) {
        for p in ch(c) {
            match p.kind() {
                "in" | "as" => out.push(self.lit(p)),
                _ if field(c, "name") == Some(p) => out.push(self.identifier(p)),
                _ if p.is_named() => out.push(self.type_(p)),
                _ => {}
            }
        }
    }

    /// `?:`, `-?:` or `+?:`: the optional marker, then the annotation.
    fn mapped_optional(&self, c: Node, out: &mut Vec<J>) {
        let text = self.src.text(c);
        let s = c.start_byte();
        let q = text.find('?').unwrap_or(0);
        let mut opt = Vec::new();
        if q > 0 {
            opt.push(self.tk(&format!("'{}'", &text[..1]), s, s + 1));
        }
        opt.push(self.tk("'?'", s + q, s + q + 1));
        out.push(r(self.src, "mappedTypeOptional", opt));
        let mut ann = vec![self.tk("':'", s + q + 1, s + q + 2)];
        ann.extend(named(c).first().map(|t| self.type_(*t)));
        out.push(r(self.src, "typeAnnotation", ann));
    }

    fn type_member(&self, n: Node) -> J {
        let inner = match n.kind() {
            "property_signature" => self.property_signature(n),
            "method_signature" => self.method_signature(n),
            "call_signature" => self.call_signature(n),
            "construct_signature" => self.construct_signature(n),
            "index_signature" => self.index_signature(n),
            _ => self.t(n),
        };
        r(self.src, "typeMember", vec![inner])
    }

    fn property_signature(&self, n: Node) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "readonly" | "?" => children.push(self.lit(c)),
                "type_annotation" => children.push(self.type_annotation(c)),
                _ if field(n, "name") == Some(c) => children.push(self.property_name(c)),
                _ => {}
            }
        }
        r(self.src, "propertySignatur", children)
    }

    fn method_signature(&self, n: Node) -> J {
        let parts = ch(n);
        if let Some(acc) = parts.iter().find(|c| matches!(c.kind(), "get" | "set")) {
            // `get x(): T` and `set x(v)` members of a type.
            let mut children = Vec::new();
            let mut head = vec![self.lit(*acc)];
            if let Some(name) = field(n, "name") {
                head.push(self.class_element_name(name));
            }
            children.push(r(self.src,
                if acc.kind() == "get" {
                    "getter"
                } else {
                    "setter"
                },
                head,
            ));
            for c in &parts {
                match c.kind() {
                    "formal_parameters" => children.extend(self.call_parameters(*c)),
                    "type_annotation" => children.push(self.type_annotation(*c)),
                    _ => {}
                }
            }
            return J::R(SPLICE, children);
        }
        let mut children = Vec::new();
        let mut sig = Vec::new();
        for c in parts {
            match c.kind() {
                "?" => children.push(self.lit(c)),
                "type_parameters" => sig.push(self.type_parameters(c)),
                "formal_parameters" => sig.extend(self.call_parameters(c)),
                "type_annotation" | "type_predicate_annotation" | "asserts_annotation" => {
                    sig.push(self.type_annotation(c));
                }
                _ if field(n, "name") == Some(c) => children.push(self.property_name(c)),
                _ => {}
            }
        }
        children.push(r(self.src, "callSignature", sig));
        r(self.src, "methodSignature", children)
    }

    /// `callSignature`.
    pub(super) fn call_signature(&self, n: Node) -> J {
        let mut sig = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "type_parameters" => sig.push(self.type_parameters(c)),
                "formal_parameters" => sig.extend(self.call_parameters(c)),
                "type_annotation" | "type_predicate_annotation" | "asserts_annotation" => {
                    sig.push(self.type_annotation(c));
                }
                _ => {}
            }
        }
        r(self.src, "callSignature", sig)
    }

    fn construct_signature(&self, n: Node) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "new" => children.push(self.lit(c)),
                "type_parameters" => children.push(self.type_parameters(c)),
                "formal_parameters" => children.extend(self.call_parameters(c)),
                "type_annotation" => children.push(self.type_annotation(c)),
                _ => {}
            }
        }
        r(self.src, "constructSignature", children)
    }

    /// `indexSignature`: `ReadOnly? '[' identifier ':' type_ ']' typeAnnotation`.
    pub(super) fn index_signature(&self, n: Node) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "readonly" | "[" | "]" | ":" => children.push(self.lit(c)),
                "type_annotation" => children.push(self.type_annotation(c)),
                _ if field(n, "name") == Some(c) => children.push(self.identifier(c)),
                _ if field(n, "index_type") == Some(c) => children.push(self.type_(c)),
                _ => {}
            }
        }
        r(self.src, "indexSignature", children)
    }
}
