//! Statements: blocks, declarations, selection, iteration, jumps and the rest.

use super::builder::{B, ch, field, is_tok, named, is_value};
use super::expressions::{Lv, wrap};
use super::node::{J, r};
use tree_sitter::Node;

/// The parts of a parenthesized `switch` selector: `(`, the expression and `)`.
const PARENTHESIZED_SELECTOR_PARTS: usize = 3;

// Statements and embedded statements.
impl B<'_, '_> {
    /// The `statement` rule.
    pub(super) fn statement(&self, n: Node) -> J {
        let inner = match n.kind() {
            "labeled_statement" => {
                let parts = ch(n);
                r(self.src,
                    "labeled_statement",
                    vec![self.ident(parts[0]), self.t(parts[1]), self.statement(parts[2])],
                )
            }
            "local_declaration_statement" => match self.var_deconstruction(n) {
                Some(statement) => statement,
                None => r(self.src, "declaration_statement", self.local_declaration(n)),
            },
            "expression_statement" if self.await_declaration(n).is_some() => {
                self.await_declaration(n).unwrap_or_else(|| self.embedded(n))
            }
            "local_function_statement" => r(self.src,
                "declaration_statement",
                vec![self.local_function(n)],
            ),
            _ => self.embedded(n),
        };
        r(self.src, "statement", vec![inner])
    }

    /// `await t;` and `await F();`: the grammar tries a declaration first and reads a local
    /// variable or a local function whose type is `await`.
    fn await_declaration(&self, n: Node) -> Option<J> {
        let parts = ch(n);
        let awaited = parts.first().filter(|p| p.kind() == "await_expression")?;
        let inner = ch(*awaited);
        let (keyword, operand) = (inner[0], *inner.get(1)?);
        let await_type = r(self.src,
            "type_",
            vec![r(self.src,
                "non_array_type",
                vec![r(self.src, "type_name", vec![r(self.src, "namespace_or_type_name", vec![self.ident(keyword)])])],
            )],
        );
        let semicolon = self.t(*parts.get(1)?);
        if operand.kind() == "identifier" {
            let declarator = r(self.src, "local_variable_declarator", vec![self.ident(operand)]);
            let declaration = r(self.src,
                "local_variable_declaration",
                vec![r(self.src, "local_variable_type", vec![await_type]), declarator],
            );
            return Some(r(self.src, "declaration_statement", vec![declaration, semicolon]));
        }
        let function = field(operand, "function").filter(|f| f.kind() == "identifier")?;
        let arguments = field(operand, "arguments").filter(|a| named(*a).is_empty())?;
        let mut out = vec![r(self.src, "return_type", vec![await_type]), self.ident(function)];
        out.extend(ch(arguments).into_iter().map(|c| self.t(c)));
        out.push(r(self.src, "method_body", vec![semicolon]));
        Some(r(self.src, "declaration_statement", vec![r(self.src, "local_function_declaration", out)]))
    }

    /// `var (a, b) = e;`: the grammar has no deconstructing declaration and reads an assignment
    /// to the call `var(a, b)`.
    fn var_deconstruction(&self, n: Node) -> Option<J> {
        let declaration = named(n).into_iter().find(|c| c.kind() == "variable_declaration")?;
        let ty = field(declaration, "type").filter(|t| t.kind() == "implicit_type")?;
        let declarator = named(declaration)
            .into_iter()
            .find(|c| c.kind() == "variable_declarator")?;
        let parts = ch(declarator);
        let tuple = parts.first().filter(|p| p.kind() == "tuple_pattern")?;
        let callee = r(self.src, "primary_expression", vec![r(self.src, "simple_name", vec![self.ident(ch(ty)[0])])]);
        let mut call = vec![callee];
        call.extend(self.tuple_pattern_arguments(*tuple));
        let target = wrap(self.src, r(self.src, "primary_expression", call), Lv::Primary, Lv::NonAssign);
        let assignment = r(self.src,
            "expression",
            vec![
                target,
                r(self.src, "assignment_operator", vec![self.t(parts[1])]),
                self.expr_at(parts[2], Lv::Expr),
            ],
        );
        let semicolon = ch(n).into_iter().find(|c| c.kind() == ";").map(|c| self.t(c));
        let mut statement = vec![r(self.src, "statement_expression", vec![assignment])];
        statement.extend(semicolon);
        Some(r(self.src, "embedded_statement", vec![r(self.src, "expression_statement", statement)]))
    }

    /// `'(' argument_list ')'` of the names of a tuple pattern.
    fn tuple_pattern_arguments(&self, n: Node) -> Vec<J> {
        let mut out = Vec::new();
        let mut list = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "(" => out.push(self.t(c)),
                ")" => {
                    out.push(r(self.src, "argument_list", std::mem::take(&mut list)));
                    out.push(self.t(c));
                }
                "," => list.push(self.t(c)),
                _ => {
                    let value = if c.kind() == "tuple_pattern" {
                        let tuple = r(self.src, "primary_expression", vec![r(self.src, "tuple_expression", self.tuple_pattern_arguments(c))]);
                        wrap(self.src, tuple, Lv::Primary, Lv::Expr)
                    } else {
                        self.expr_at(c, Lv::Expr)
                    };
                    list.push(r(self.src, "argument", vec![r(self.src, "argument_value", vec![value])]));
                }
            }
        }
        out
    }

    pub(super) fn embedded(&self, n: Node) -> J {
        let inner = match n.kind() {
            "block" => self.block(n),
            "empty_statement" => r(self.src, "empty_statement", vec![self.t(ch(n)[0])]),
            "expression_statement" => {
                let parts = ch(n);
                let mut out = vec![self.statement_expression(parts[0])];
                out.extend(parts.get(1).map(|&s| self.t(s)));
                r(self.src, "expression_statement", out)
            }
            // `throw e;` matches `expression_statement` with a throw expression first.
            "throw_statement" if named(n).len() == 1 => {
                let parts = ch(n);
                let throw = r(self.src,
                    "operator_expression",
                    vec![self.t(parts[0]), self.expr_at(parts[1], Lv::Operator)],
                );
                let expression = wrap(self.src, throw, Lv::Operator, Lv::Expr);
                r(self.src,
                    "expression_statement",
                    vec![r(self.src, "statement_expression", vec![expression]), self.t(parts[2])],
                )
            }
            "if_statement" => r(self.src, "selection_statement", vec![self.if_statement(n)]),
            "switch_statement" => r(self.src, "selection_statement", vec![self.switch_statement(n)]),
            "while_statement" | "do_statement" | "for_statement" | "foreach_statement" => {
                r(self.src, "iteration_statement", vec![self.iteration(n)])
            }
            "break_statement" | "continue_statement" | "goto_statement" | "return_statement"
            | "throw_statement" => r(self.src, "jump_statement", vec![self.jump(n)]),
            "try_statement" => self.try_statement(n),
            "checked_statement" => {
                let parts = ch(n);
                let kind = if self.text(parts[0]) == "checked" {
                    "checked_statement"
                } else {
                    "unchecked_statement"
                };
                r(self.src, kind, vec![self.t(parts[0]), self.block(parts[1])])
            }
            "lock_statement" => self.lock_statement(n),
            "using_statement" => self.using_statement(n),
            "yield_statement" => r(self.src,
                "yield_statement",
                ch(n)
                .into_iter()
                .map(|c| {
                    if is_value(c) {
                        self.expr_at(c, Lv::Expr)
                    } else {
                        self.t(c)
                    }
                })
                .collect(),
            ),
            "unsafe_statement" => {
                let parts = ch(n);
                r(self.src, "unsafe_statement", vec![self.t(parts[0]), self.block(parts[1])])
            }
            "fixed_statement" => self.fixed_statement(n),
            _ => r(self.src, "empty_statement", Vec::new()),
        };
        r(self.src, "embedded_statement", vec![inner])
    }

    pub(super) fn statement_expression(&self, n: Node) -> J {
        r(self.src, "statement_expression", vec![self.expr_at(n, Lv::Expr)])
    }

    pub(super) fn block(&self, n: Node) -> J {
        let parts = ch(n);
        let mut out = vec![self.t(parts[0])];
        let statements: Vec<J> = parts[1..parts.len() - 1]
            .iter()
            .map(|&c| self.statement(c))
            .collect();
        if !statements.is_empty() {
            out.push(r(self.src, "statement_list", statements));
        }
        out.push(self.t(parts[parts.len() - 1]));
        r(self.src, "block", out)
    }
}

// Local declarations.
impl B<'_, '_> {
    /// `declaration_statement` children of a local declaration: variables, constants or a using
    /// declaration.
    fn local_declaration(&self, n: Node) -> Vec<J> {
        let parts = ch(n);
        let declaration = parts.iter().copied().find(|c| c.kind() == "variable_declaration");
        let semi = parts.iter().rev().copied().find(|c| is_tok(*c, ";"));
        let Some(declaration) = declaration else {
            return Vec::new();
        };
        if parts.iter().any(|c| self.text(*c) == "const") {
            let konst = parts.iter().copied().find(|c| self.text(*c) == "const");
            let mut out: Vec<J> = konst.map(|c| self.t(leaf(c))).into_iter().collect();
            out.push(self.ty(named(declaration)[0]));
            out.push(self.constant_declarators(declaration));
            let mut statement = vec![r(self.src, "local_constant_declaration", out)];
            statement.extend(semi.map(|s| self.t(s)));
            return statement;
        }
        if let Some(using) = parts.iter().copied().find(|c| is_tok(*c, "using")) {
            let mut out = Vec::new();
            if let Some(a) = parts.iter().copied().find(|c| is_tok(*c, "await")) {
                out.push(self.t(a));
            }
            out.push(self.t(using));
            out.push(self.local_variables(declaration, "non_ref_local_variable_declaration", &[]));
            out.extend(semi.map(|s| self.t(s)));
            return vec![r(self.src, "using_declaration", out)];
        }
        let prefix: Vec<Node> = parts
            .iter()
            .copied()
            .take_while(|c| c.id() != declaration.id())
            .collect();
        let mut statement =
            vec![self.local_variables(declaration, "local_variable_declaration", &prefix)];
        statement.extend(semi.map(|s| self.t(s)));
        statement
    }

    /// A local variable declaration: `scoped`, `ref`/`ref readonly`, the type and declarators.
    pub(super) fn local_variables(&self, declaration: Node, kind: &'static str, prefix: &[Node]) -> J {
        let mut out = Vec::new();
        let mut ty = named(declaration)[0];
        let mut refs: Vec<Node> = prefix.iter().map(|&c| leaf(c)).collect();
        loop {
            match ty.kind() {
                "scoped_type" => {
                    let parts = ch(ty);
                    refs.push(parts[0]);
                    ty = parts[1];
                }
                "ref_type" => {
                    let parts = ch(ty);
                    refs.extend(parts[..parts.len() - 1].iter().copied());
                    ty = parts[parts.len() - 1];
                }
                _ => break,
            }
        }
        let mut kinds = Vec::new();
        for c in refs {
            match self.text(c) {
                "scoped" => out.push(self.t(c)),
                "ref" | "readonly" => kinds.push(self.t(c)),
                _ => {}
            }
        }
        if !kinds.is_empty() {
            out.push(r(self.src, "ref_kind", kinds));
        }
        out.push(self.local_variable_type(ty));
        for c in ch(declaration).into_iter().skip(1) {
            if c.kind() == "," {
                out.push(self.t(c));
            } else {
                out.push(self.local_declarator(c));
            }
        }
        r(self.src, kind, out)
    }

    pub(super) fn local_variable_type(&self, n: Node) -> J {
        if n.kind() == "implicit_type" {
            r(self.src, "local_variable_type", vec![self.t(n)])
        } else {
            r(self.src, "local_variable_type", vec![self.ty(n)])
        }
    }

    fn local_declarator(&self, n: Node) -> J {
        let mut out = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "=" => out.push(self.t(c)),
                "identifier" if out.is_empty() => out.push(self.ident(c)),
                "ref_expression" => {
                    let parts = ch(c);
                    out.push(self.t(parts[0]));
                    out.push(r(self.src, "local_variable_initializer", vec![self.initializer(parts[1])]));
                }
                _ => out.push(r(self.src, "local_variable_initializer", vec![self.initializer(c)])),
            }
        }
        r(self.src, "local_variable_declarator", out)
    }

    fn local_function(&self, n: Node) -> J {
        let mut out = Vec::new();
        out.extend(self.attributes(n));
        let ty = field(n, "type");
        for c in ch(n) {
            match c.kind() {
                "modifier" => out.push(r(self.src, "local_function_modifier", vec![self.t(ch(c)[0])])),
                "identifier" if ty.is_none_or(|t| t.id() != c.id()) => out.push(self.ident(c)),
                "type_parameter_list" => out.push(self.type_parameter_list(c)),
                "parameter_list" => out.extend(self.parameters(c)),
                "type_parameter_constraints_clause" => out.push(self.constraints_clause(c)),
                _ if ty.is_some_and(|t| t.id() == c.id()) => out.push(self.return_type(c)),
                _ => {}
            }
        }
        out.push(self.method_body(n));
        r(self.src, "local_function_declaration", out)
    }
}

// Conditions and switch statements.
impl B<'_, '_> {
    fn boolean(&self, n: Node) -> J {
        r(self.src, "boolean_expression", vec![self.expr_at(n, Lv::Expr)])
    }

    fn if_statement(&self, n: Node) -> J {
        let mut out = Vec::new();
        let condition = field(n, "condition");
        for c in ch(n) {
            match c.kind() {
                "if" | "(" | ")" | "else" => out.push(self.t(c)),
                _ if condition.is_some_and(|t| t.id() == c.id()) => out.push(self.boolean(c)),
                _ => out.push(self.embedded(c)),
            }
        }
        r(self.src, "if_statement", out)
    }

    fn switch_statement(&self, n: Node) -> J {
        let parts = ch(n);
        let mut out = vec![self.t(parts[0])];
        let mut i = 1;
        if parts[i].kind() == "(" {
            out.push(r(self.src,
                "selector_expression",
                vec![self.t(parts[i]), self.expr_at(parts[i + 1], Lv::Expr), self.t(parts[i + 2])],
            ));
            i += PARENTHESIZED_SELECTOR_PARTS;
        } else {
            out.push(r(self.src, "selector_expression", vec![self.tuple_expression(parts[i])]));
            i += 1;
        }
        let body = parts[i];
        let mut block = Vec::new();
        // tree-sitter gives a label without statements a section of its own; the grammar puts
        // it in the next section.
        let mut pending = Vec::new();
        for c in ch(body) {
            if c.kind() != "switch_section" {
                block.push(self.t(c));
                continue;
            }
            pending.push(c);
            if named(c).iter().any(|s| s.kind().ends_with("statement") || s.kind() == "block") {
                block.push(self.switch_section(&std::mem::take(&mut pending)));
            }
        }
        if !pending.is_empty() {
            block.insert(block.len() - 1, self.switch_section(&pending));
        }
        out.push(r(self.src, "switch_block", block));
        r(self.src, "switch_statement", out)
    }

    fn switch_section(&self, sections: &[Node]) -> J {
        let mut out = Vec::new();
        let mut label = Vec::new();
        let mut statements = Vec::new();
        for c in sections.iter().flat_map(|&n| ch(n)) {
            match c.kind() {
                "case" | "default" => label.push(self.t(c)),
                ":" => {
                    label.push(self.t(c));
                    out.push(r(self.src, "switch_label", std::mem::take(&mut label)));
                }
                "when_clause" => label.push(self.case_guard(c)),
                _ if !label.is_empty() => label.push(self.pattern(c)),
                _ => statements.push(self.statement(c)),
            }
        }
        if !statements.is_empty() {
            out.push(r(self.src, "statement_list", statements));
        }
        r(self.src, "switch_section", out)
    }

    pub(super) fn case_guard(&self, n: Node) -> J {
        let parts = ch(n);
        r(self.src,
            "case_guard",
            vec![self.t(parts[0]), self.expr_at(parts[1], Lv::Operator)],
        )
    }
}

// Loops.
impl B<'_, '_> {
    fn iteration(&self, n: Node) -> J {
        match n.kind() {
            "while_statement" | "do_statement" => {
                let condition = field(n, "condition");
                let out = ch(n)
                    .into_iter()
                    .map(|c| {
                        if condition.is_some_and(|t| t.id() == c.id()) {
                            self.boolean(c)
                        } else if is_value(c) {
                            self.embedded(c)
                        } else {
                            self.t(c)
                        }
                    })
                    .collect();
                let kind = if n.kind() == "do_statement" { "do_statement" } else { "while_statement" };
                r(self.src, kind, out)
            }
            "for_statement" => self.for_statement(n),
            _ => self.foreach_statement(n),
        }
    }

    fn for_statement(&self, n: Node) -> J {
        let parts = ch(n);
        let mut out = Vec::new();
        let mut section = 0;
        let mut pending: Vec<Node> = Vec::new();
        for &c in &parts {
            match c.kind() {
                "for" | "(" => out.push(self.t(c)),
                ";" | ")" => {
                    if !pending.is_empty() {
                        out.push(self.for_section(section, &pending));
                        pending.clear();
                    }
                    out.push(self.t(c));
                    section += 1;
                }
                "," => pending.push(c),
                _ if section > 2 => out.push(self.embedded(c)),
                _ => pending.push(c),
            }
        }
        r(self.src, "for_statement", out)
    }

    fn for_section(&self, section: usize, parts: &[Node]) -> J {
        match section {
            0 if parts[0].kind() == "variable_declaration" => r(self.src,
                "for_initializer",
                vec![self.local_variables(parts[0], "local_variable_declaration", &[])],
            ),
            0 => r(self.src, "for_initializer", vec![self.statement_expressions(parts)]),
            1 => r(self.src, "for_condition", vec![self.boolean(parts[0])]),
            _ => r(self.src, "for_iterator", vec![self.statement_expressions(parts)]),
        }
    }

    fn statement_expressions(&self, parts: &[Node]) -> J {
        r(self.src,
            "statement_expression_list",
            parts
            .iter()
            .map(|&c| {
                if c.kind() == "," {
                    self.t(c)
                } else {
                    self.statement_expression(c)
                }
            })
            .collect(),
        )
    }

    fn foreach_statement(&self, n: Node) -> J {
        let ty = field(n, "type");
        let left = field(n, "left");
        let right = field(n, "right");
        let mut out = Vec::new();
        for c in ch(n) {
            if ty.is_some_and(|t| t.id() == c.id()) {
                if left.is_some_and(|l| l.kind() != "identifier") {
                    continue;
                }
                out.extend(self.foreach_type(c));
            } else if left.is_some_and(|t| t.id() == c.id()) {
                if c.kind() == "identifier" {
                    out.push(self.ident(c));
                } else {
                    out.push(self.deconstruction_tuple(c));
                }
            } else if right.is_some_and(|t| t.id() == c.id()) {
                out.push(self.expr_at(c, Lv::Expr));
            } else if is_value(c) {
                out.push(self.embedded(c));
            } else {
                out.push(self.t(c));
            }
        }
        r(self.src, "foreach_statement", out)
    }

    /// `ref_kind? local_variable_type` of a foreach variable.
    fn foreach_type(&self, n: Node) -> Vec<J> {
        if n.kind() == "ref_type" {
            let parts = ch(n);
            let kinds = parts[..parts.len() - 1].iter().map(|&c| self.t(c)).collect();
            vec![r(self.src, "ref_kind", kinds), self.local_variable_type(parts[parts.len() - 1])]
        } else {
            vec![self.local_variable_type(n)]
        }
    }

    /// `'var' deconstruction_tuple` of `foreach (var (a, b) in ...)`.
    fn deconstruction_tuple(&self, n: Node) -> J {
        let var = n
            .prev_named_sibling()
            .map(|t| self.t(t))
            .into_iter()
            .collect::<Vec<_>>();
        let mut out = var;
        out.push(self.deconstruction_inner(n));
        r(self.src, "deconstruction_expression", out)
    }

    fn deconstruction_inner(&self, n: Node) -> J {
        let out = ch(n)
            .into_iter()
            .map(|c| match c.kind() {
                "(" | ")" | "," => self.t(c),
                "identifier" | "discard" => r(self.src, "deconstruction_element", vec![self.ident(c)]),
                "argument" => self.deconstruction_argument(c),
                _ => r(self.src, "deconstruction_element", vec![self.deconstruction_inner(c)]),
            })
            .collect();
        r(self.src, "deconstruction_tuple", out)
    }

    /// An element of `foreach ((string name, var value) in ...)`: a typed name, a name or a tuple.
    fn deconstruction_argument(&self, n: Node) -> J {
        let element = match ch(n)[..] {
            [inner] if inner.kind() == "tuple_expression" => self.deconstruction_inner(inner),
            [inner] if inner.kind() == "identifier" => self.ident(inner),
            [inner] => self.expr_at(inner, Lv::Expr),
            _ => self.deconstruction_inner(n),
        };
        r(self.src, "deconstruction_element", vec![element])
    }
}

// Jumps, try and resource statements.
impl B<'_, '_> {
    fn jump(&self, n: Node) -> J {
        let mut out = Vec::new();
        let goto = n.kind() == "goto_statement";
        let parts = ch(n);
        for (i, &c) in parts.iter().enumerate() {
            if !is_value(c) {
                out.push(self.t(c));
            } else if goto && parts[i - 1].kind() == "case" {
                out.push(self.constant_expression(c));
            } else if goto {
                out.push(self.ident(c));
            } else if i > 0 && is_tok(parts[i - 1], "ref") {
                out.push(r(self.src, "variable_reference", vec![self.expr_at(c, Lv::Expr)]));
            } else if c.kind() == "ref_expression" {
                let inner = ch(c);
                out.push(self.t(inner[0]));
                out.push(r(self.src, "variable_reference", vec![self.expr_at(inner[1], Lv::Expr)]));
            } else {
                out.push(self.expr_at(c, Lv::Expr));
            }
        }
        let kind = match n.kind() {
            "break_statement" => "break_statement",
            "continue_statement" => "continue_statement",
            "goto_statement" => "goto_statement",
            "return_statement" => "return_statement",
            _ => "throw_statement",
        };
        r(self.src, kind, out)
    }

    fn try_statement(&self, n: Node) -> J {
        let parts = ch(n);
        let mut out = vec![self.t(parts[0]), self.block(parts[1])];
        let mut catches = Vec::new();
        for &c in &parts[2..] {
            match c.kind() {
                "catch_clause" => catches.push(self.catch_clause(c)),
                "finally_clause" => {
                    if !catches.is_empty() {
                        out.push(r(self.src, "catch_clauses", std::mem::take(&mut catches)));
                    }
                    let f = ch(c);
                    out.push(r(self.src, "finally_clause", vec![self.t(f[0]), self.block(f[1])]));
                }
                _ => {}
            }
        }
        if !catches.is_empty() {
            out.push(r(self.src, "catch_clauses", catches));
        }
        r(self.src, "try_statement", out)
    }

    fn catch_clause(&self, n: Node) -> J {
        let parts = ch(n);
        let mut out = vec![self.t(parts[0])];
        let mut general = true;
        for &c in &parts[1..] {
            match c.kind() {
                "catch_declaration" => {
                    general = false;
                    let mut spec = Vec::new();
                    for p in ch(c) {
                        match p.kind() {
                            "(" | ")" => spec.push(self.t(p)),
                            _ if field(c, "name").is_some_and(|f| f.id() == p.id()) => {
                                spec.push(self.ident(p));
                            }
                            _ => spec.push(self.ty(p)),
                        }
                    }
                    out.push(r(self.src, "exception_specifier", spec));
                }
                "catch_filter_clause" => {
                    general = false;
                    let f = ch(c);
                    out.push(r(self.src,
                        "exception_filter",
                        vec![self.t(f[0]), self.t(f[1]), self.boolean(f[2]), self.t(f[3])],
                    ));
                }
                _ => out.push(self.block(c)),
            }
        }
        r(self.src,
            if general { "general_catch_clause" } else { "specific_catch_clause" },
            out,
        )
    }

    fn lock_statement(&self, n: Node) -> J {
        let parts = ch(n);
        r(self.src,
            "lock_statement",
            vec![
                self.t(parts[0]),
                self.t(parts[1]),
                self.expr_at(parts[2], Lv::Expr),
                self.t(parts[3]),
                self.embedded(parts[4]),
            ],
        )
    }

    fn using_statement(&self, n: Node) -> J {
        let mut out = Vec::new();
        let body = field(n, "body");
        for c in ch(n) {
            match c.kind() {
                "await" | "using" | "(" | ")" => out.push(self.t(c)),
                _ if body.is_some_and(|b| b.id() == c.id()) => out.push(self.embedded(c)),
                "variable_declaration" => out.push(r(self.src,
                    "resource_acquisition",
                    vec![self.local_variables(c, "non_ref_local_variable_declaration", &[])],
                )),
                _ => out.push(r(self.src, "resource_acquisition", vec![self.expr_at(c, Lv::Expr)])),
            }
        }
        r(self.src, "using_statement", out)
    }

    fn fixed_statement(&self, n: Node) -> J {
        let mut out = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "fixed" | "(" | ")" => out.push(self.t(c)),
                "variable_declaration" => {
                    let parts = ch(c);
                    out.push(r(self.src, "pointer_type", match self.ty(parts[0]) {
                        J::R("type_", mut inner) if inner.len() == 1 => match inner.remove(0) {
                            J::R("pointer_type", p) => p,
                            other => vec![other],
                        },
                        other => vec![other],
                    }));
                    let mut declarators = Vec::new();
                    for d in &parts[1..] {
                        if d.kind() == "," {
                            declarators.push(self.t(*d));
                        } else {
                            declarators.push(self.fixed_declarator(*d));
                        }
                    }
                    out.push(r(self.src, "fixed_pointer_declarators", declarators));
                }
                _ => out.push(self.embedded(c)),
            }
        }
        r(self.src, "fixed_statement", out)
    }

    fn fixed_declarator(&self, n: Node) -> J {
        let parts = ch(n);
        let value = parts[2];
        let init = if value.kind() == "prefix_unary_expression" && self.text(ch(value)[0]) == "&" {
            let inner = ch(value);
            vec![self.t(inner[0]), r(self.src, "variable_reference", vec![self.expr_at(inner[1], Lv::Expr)])]
        } else {
            vec![self.expr_at(value, Lv::Expr)]
        };
        r(self.src,
            "fixed_pointer_declarator",
            vec![
                self.ident(parts[0]),
                self.t(parts[1]),
                r(self.src, "fixed_pointer_initializer", init),
            ],
        )
    }
}

fn leaf(n: Node) -> Node {
    if n.kind() == "modifier" { ch(n)[0] } else { n }
}
