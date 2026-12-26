//! Patterns: `pattern` down to `primary_pattern` and the pattern forms.

use super::builder::{B, ch, field, is_tok, named};
use super::expressions::Lv;
use super::node::{J, r};
use tree_sitter::Node;

/// The children of the shortest argument list that holds an argument: `(`, the argument and `)`.
const ARGUMENT_LIST_MIN_CHILDREN: usize = 3;

// Patterns and their primary forms.
impl B<'_, '_> {
    /// The `pattern` rule. tree-sitter lets `not` take an `and` or `or` pattern, the grammar
    /// binds it tighter, so the operands are flattened and regrouped.
    pub(super) fn pattern(&self, n: Node) -> J {
        let mut items = Vec::new();
        flatten(n, &mut items);
        let mut out = Vec::new();
        let mut ands: Vec<J> = Vec::new();
        for item in items {
            match item {
                Item::Pattern(nots, p) => ands.push(self.negated(&nots, p)),
                Item::Op(op) if op.kind() == "and" => ands.push(self.t(op)),
                Item::Op(op) => {
                    out.push(r(self.src, "conjunctive_pattern", std::mem::take(&mut ands)));
                    out.push(self.t(op));
                }
            }
        }
        out.push(r(self.src, "conjunctive_pattern", ands));
        r(self.src, "pattern", vec![r(self.src, "disjunctive_pattern", out)])
    }

    fn negated(&self, nots: &[Node], n: Node) -> J {
        let mut j = r(self.src, "negated_pattern", vec![r(self.src, "primary_pattern", vec![self.primary_pattern(n)])]);
        for &not in nots.iter().rev() {
            j = r(self.src, "negated_pattern", vec![self.t(not), j]);
        }
        j
    }

    fn primary_pattern(&self, n: Node) -> J {
        match n.kind() {
            "constant_pattern" => self.constant_pattern(self.constant_of(named(n)[0])),
            "relational_pattern" => {
                let parts = ch(n);
                r(self.src,
                    "relational_pattern",
                    vec![self.t(parts[0]), self.expr_at(parts[1], Lv::Shift)],
                )
            }
            "type_pattern" => self.type_as_pattern_inner(named(n)[0]),
            "declaration_pattern" => self.declaration_pattern(n),
            "var_pattern" => {
                let parts = ch(n);
                r(self.src, "var_pattern", vec![self.t(parts[0]), self.designation(parts[1])])
            }
            "discard" => r(self.src, "discard_pattern", vec![self.t(n)]),
            "recursive_pattern" => self.recursive_pattern(n),
            "list_pattern" => self.list_pattern(n),
            "parenthesized_pattern" => {
                let parts = ch(n);
                let subpattern = r(self.src, "subpattern", vec![self.pattern(parts[1])]);
                r(self.src,
                    "positional_pattern",
                    vec![self.t(parts[0]), r(self.src, "subpatterns", vec![subpattern]), self.t(parts[2])],
                )
            }
            "identifier" if self.text(n) == "_" => r(self.src, "discard_pattern", vec![self.t(n)]),
            _ => self.constant_pattern(n),
        }
    }

    fn constant_pattern(&self, n: Node) -> J {
        if n.kind() == "tuple_expression" {
            return self.tuple_as_positional(n);
        }
        if let Some(positional) = self.invocation_as_positional(n) {
            return positional;
        }
        if n.kind() == "identifier" && self.text(n) == "_" {
            return r(self.src, "discard_pattern", vec![self.t(n)]);
        }
        r(self.src, "constant_pattern", vec![self.expr_at(n, Lv::Shift)])
    }

    /// `x is var (a, b)`: tree-sitter reads a call of `x is var`, the grammar a var pattern with a
    /// tuple designation.
    pub(super) fn var_tuple_test(&self, n: Node) -> Option<J> {
        let function = field(n, "function").filter(|f| f.kind() == "is_expression")?;
        let [left, is, var] = ch(function)[..] else {
            return None;
        };
        let parts = ch(field(n, "arguments")?);
        if var.kind() != "implicit_type" || parts.len() < ARGUMENT_LIST_MIN_CHILDREN {
            return None;
        }
        let mut list = Vec::new();
        for &c in &parts[1..parts.len() - 1] {
            if is_tok(c, ",") {
                list.push(self.t(c));
                continue;
            }
            let [name] = named(c)[..] else {
                return None;
            };
            if name.kind() != "identifier" || field(c, "name").is_some() {
                return None;
            }
            list.push(r(self.src, "designation", vec![self.simple_designation(name)]));
        }
        let tuple = r(self.src,
            "tuple_designation",
            vec![self.t(parts[0]), r(self.src, "designations", list), self.t(parts[parts.len() - 1])],
        );
        let var_pattern = r(self.src, "var_pattern", vec![self.t(var), r(self.src, "designation", vec![tuple])]);
        let pattern = r(self.src,
            "pattern",
            vec![r(self.src,
                "disjunctive_pattern",
                vec![r(self.src,
                    "conjunctive_pattern",
                    vec![r(self.src, "negated_pattern", vec![r(self.src, "primary_pattern", vec![var_pattern])])],
                )],
            )],
        );
        Some(r(self.src, "operator_expression", vec![self.expr_at(left, Lv::Operator), self.t(is), pattern]))
    }
}

// Expressions read as patterns.
impl B<'_, '_> {
    /// `Type(a, b)` read as a positional pattern, which the grammar tries before a constant.
    fn invocation_as_positional(&self, n: Node) -> Option<J> {
        if n.kind() != "invocation_expression" {
            return None;
        }
        let function = field(n, "function")?;
        let args = field(n, "arguments")?;
        let plain = named(args)
            .iter()
            .all(|a| named(*a).len() == 1 + usize::from(field(*a, "name").is_some()));
        if !Self::is_type_like(function) || !plain {
            return None;
        }
        let J::R(_, mut out) = self.tuple_as_positional(args) else {
            return None;
        };
        out.insert(0, self.ty(function));
        Some(r(self.src, "positional_pattern", out))
    }

    /// A tuple read as a pattern: `positional_pattern` with one subpattern per element.
    fn tuple_as_positional(&self, n: Node) -> J {
        let parts = ch(n);
        let mut out = vec![self.t(parts[0])];
        let mut list = Vec::new();
        for &c in &parts[1..parts.len() - 1] {
            if c.kind() == "," {
                list.push(self.t(c));
                continue;
            }
            let inner = ch(c);
            // `Name: value` keeps the name and colon as the first two children.
            let value = inner[inner.len() - 1];
            let mut sub = Vec::new();
            if field(c, "name").is_some() {
                sub.push(self.ident(inner[0]));
                sub.push(self.t(inner[1]));
            }
            sub.push(self.expression_as_pattern(value));
            list.push(r(self.src, "subpattern", sub));
        }
        if !list.is_empty() {
            out.push(r(self.src, "subpatterns", list));
        }
        out.push(self.t(parts[parts.len() - 1]));
        r(self.src, "positional_pattern", out)
    }

    /// An expression in a pattern position, as the pattern it reads as.
    fn expression_as_pattern(&self, n: Node) -> J {
        let primary = match n.kind() {
            "declaration_expression" => {
                let ty = field(n, "type").unwrap_or(n);
                let name = field(n, "name").unwrap_or(n);
                self.declaration_like(ty, name)
            }
            "tuple_expression" => self.tuple_as_positional(n),
            _ => self.constant_pattern(n),
        };
        r(self.src,
            "pattern",
            vec![r(self.src,
                "disjunctive_pattern",
                vec![r(self.src,
                    "conjunctive_pattern",
                    vec![r(self.src, "negated_pattern", vec![r(self.src, "primary_pattern", vec![primary])])],
                )],
            )],
        )
    }

    /// A type after `is`: a constant pattern when the type reads as an expression.
    pub(super) fn type_as_pattern(&self, n: Node) -> J {
        let primary = self.type_as_pattern_inner(n);
        r(self.src,
            "pattern",
            vec![r(self.src,
                "disjunctive_pattern",
                vec![r(self.src,
                    "conjunctive_pattern",
                    vec![r(self.src, "negated_pattern", vec![r(self.src, "primary_pattern", vec![primary])])],
                )],
            )],
        )
    }

    fn type_as_pattern_inner(&self, n: Node) -> J {
        if matches!(n.kind(), "identifier" | "generic_name" | "qualified_name") {
            r(self.src, "constant_pattern", vec![self.expr_at(n, Lv::Shift)])
        } else {
            r(self.src, "type_pattern", vec![self.ty(n)])
        }
    }
}

// Declaration patterns and designations.
impl B<'_, '_> {
    fn declaration_pattern(&self, n: Node) -> J {
        let ty = field(n, "type").unwrap_or(n);
        // A discard or a tuple designation carries no `name` field.
        let name = field(n, "name").or_else(|| ch(n).into_iter().find(|c| matches!(c.kind(), "discard" | "parenthesized_variable_designation"))).unwrap_or(n);
        self.declaration_like(ty, name)
    }

    fn declaration_like(&self, ty: Node, name: Node) -> J {
        if ty.kind() == "implicit_type" {
            return r(self.src, "var_pattern", vec![self.t(ty), self.designation(name)]);
        }
        r(self.src, "declaration_pattern", vec![self.ty(ty), self.simple_designation(name)])
    }

    fn designation(&self, n: Node) -> J {
        if n.kind() == "parenthesized_variable_designation" {
            let parts = ch(n);
            let mut out = vec![self.t(parts[0])];
            let mut list = Vec::new();
            for &c in &parts[1..parts.len() - 1] {
                if c.kind() == "," {
                    list.push(self.t(c));
                } else {
                    list.push(self.designation(c));
                }
            }
            if !list.is_empty() {
                out.push(r(self.src, "designations", list));
            }
            out.push(self.t(parts[parts.len() - 1]));
            return r(self.src, "designation", vec![r(self.src, "tuple_designation", out)]);
        }
        r(self.src, "designation", vec![self.simple_designation(n)])
    }

    fn simple_designation(&self, n: Node) -> J {
        if self.text(n) == "_" {
            r(self.src, "simple_designation", vec![r(self.src, "discard_designation", vec![self.t(n)])])
        } else {
            r(self.src,
                "simple_designation",
                vec![r(self.src, "single_variable_designation", vec![self.ident(n)])],
            )
        }
    }
}

// Recursive and list patterns.
impl B<'_, '_> {
    fn recursive_pattern(&self, n: Node) -> J {
        let mut out = Vec::new();
        let mut positional = false;
        for c in ch(n) {
            match c.kind() {
                "positional_pattern_clause" => {
                    positional = true;
                    let parts = ch(c);
                    out.push(self.t(parts[0]));
                    let subs = self.subpatterns(&parts[1..parts.len() - 1]);
                    out.extend(subs);
                    out.push(self.t(parts[parts.len() - 1]));
                }
                "property_pattern_clause" => {
                    let parts = ch(c);
                    let mut sub = vec![self.t(parts[0])];
                    let inner: Vec<Node> = parts[1..parts.len() - 1].to_vec();
                    let trailing = inner.last().is_some_and(|p| is_tok(*p, ","));
                    let items = if trailing { &inner[..inner.len() - 1] } else { &inner[..] };
                    sub.extend(self.subpatterns(items));
                    if trailing {
                        sub.push(self.t(inner[inner.len() - 1]));
                    }
                    sub.push(self.t(parts[parts.len() - 1]));
                    out.push(r(self.src, "property_subpattern", sub));
                }
                _ if field(n, "name").is_some_and(|f| f.id() == c.id()) => {
                    out.push(self.simple_designation(c));
                }
                _ if field(n, "type").is_some_and(|f| f.id() == c.id()) => out.push(self.ty(c)),
                "identifier" | "discard" => out.push(self.simple_designation(c)),
                _ => out.push(self.ty(c)),
            }
        }
        r(self.src, if positional { "positional_pattern" } else { "property_pattern" }, out)
    }

    /// `subpatterns` of the items between the delimiters, if there are any.
    fn subpatterns(&self, items: &[Node]) -> Option<J> {
        if items.is_empty() {
            return None;
        }
        let out = items
            .iter()
            .map(|&c| {
                if c.kind() == "," {
                    self.t(c)
                } else {
                    self.subpattern(c)
                }
            })
            .collect();
        Some(r(self.src, "subpatterns", out))
    }

    fn subpattern(&self, n: Node) -> J {
        let parts = ch(n);
        let mut out = Vec::new();
        if parts.len() > 1 {
            self.subpattern_name(parts[0], &mut out);
            out.push(self.t(parts[1]));
        }
        out.push(self.pattern(parts[parts.len() - 1]));
        r(self.src, "subpattern", out)
    }

    fn subpattern_name(&self, n: Node, out: &mut Vec<J>) {
        if n.kind() == "member_access_expression" {
            let parts = ch(n);
            self.subpattern_name(parts[0], out);
            out.push(self.t(parts[1]));
            out.push(self.ident(parts[2]));
        } else {
            out.push(self.ident(n));
        }
    }

    fn list_pattern(&self, n: Node) -> J {
        let out = ch(n)
            .into_iter()
            .map(|c| match c.kind() {
                "[" | "]" | "," => self.t(c),
                "slice_pattern" => {
                    let parts = ch(c);
                    let mut slice = vec![self.t(parts[0])];
                    if let Some(&p) = parts.get(1) {
                        slice.push(self.pattern(p));
                    }
                    r(self.src, "list_pattern_element", vec![r(self.src, "slice_pattern", slice)])
                }
                "identifier" | "discard" if field(n, "name").is_some_and(|f| f.id() == c.id()) => {
                    self.simple_designation(c)
                }
                _ => r(self.src, "list_pattern_element", vec![self.pattern(c)]),
            })
            .collect();
        r(self.src, "list_pattern", out)
    }
}

enum Item<'t> {
    Pattern(Vec<Node<'t>>, Node<'t>),
    Op(Node<'t>),
}

fn flatten<'t>(n: Node<'t>, out: &mut Vec<Item<'t>>) {
    match n.kind() {
        "or_pattern" | "and_pattern" => {
            let parts = ch(n);
            flatten(parts[0], out);
            out.push(Item::Op(parts[1]));
            flatten(parts[2], out);
        }
        "negated_pattern" => {
            let parts = ch(n);
            let at = out.len();
            flatten(parts[1], out);
            if let Some(Item::Pattern(nots, _)) = out.get_mut(at) {
                nots.insert(0, parts[0]);
            }
        }
        _ => out.push(Item::Pattern(Vec::new(), n)),
    }
}
