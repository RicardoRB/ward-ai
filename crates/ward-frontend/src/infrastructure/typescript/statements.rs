//! The program and its statements.

use ward_frontend_core::infrastructure::source::Src;
use super::builder::{B, ch, field, named};
use super::node::{J, r};
use tree_sitter::Node;

fn statement(src: &Src, inner: J) -> J {
    r(src, "statement", vec![inner])
}

// The program and its elements.
impl B<'_, '_> {
    /// `program`: `HashBangLine? sourceElements? EOF`.
    pub(super) fn program(&self, root: Node) -> J {
        let mut children = Vec::new();
        let mut items = Vec::new();
        for c in ch(root) {
            if c.kind() == "hash_bang_line" {
                children.push(self.tk("HashBangLine", c.start_byte(), c.end_byte()));
            } else {
                items.push(c);
            }
        }
        if !items.is_empty() {
            children.push(self.source_elements(&items));
        }
        children.push(J::T(self.src.eof()));
        r(self.src, "program", children)
    }

    /// `sourceElements`: one `sourceElement` per statement.
    pub(super) fn source_elements(&self, items: &[Node]) -> J {
        r(self.src,
            "sourceElements",
            items.iter().filter(|n| !self.is_consumed_semicolon(**n)).map(|n| self.source_element(*n)).collect(),
        )
    }

    fn source_element(&self, n: Node) -> J {
        if self.ts() && n.kind() == "export_statement" && self.export_prefix(n) {
            let parts = ch(n);
            let export = parts.iter().find(|c| c.kind() == "export").copied();
            let decl = field(n, "declaration");
            if let (Some(export), Some(decl)) = (export, decl) {
                return r(self.src,
                    "sourceElement",
                    vec![self.lit(export), self.statement(decl)],
                );
            }
        }
        r(self.src, "sourceElement", vec![self.statement(n)])
    }

    /// Whether the `export` of a top-level statement is the prefix of `sourceElement`.
    fn export_prefix(&self, n: Node) -> bool {
        let parts = ch(n);
        let decorated = parts.first().is_some_and(|c| c.kind() == "decorator");
        !decorated
            && field(n, "declaration").is_some()
            && !parts
                .iter()
                .any(|c| matches!(c.kind(), "default" | "*" | "export_clause"))
    }

    /// `statementList`.
    pub(super) fn statement_list(&self, items: &[Node]) -> J {
        r(self.src,
            "statementList",
            items.iter().filter(|n| !self.is_consumed_semicolon(**n)).map(|n| self.statement(*n)).collect(),
        )
    }

    /// Whether `n` is the `;` of a shorthand ambient module, which the declaration took as its `eos`.
    fn is_consumed_semicolon(&self, n: Node) -> bool {
        n.kind() == "empty_statement" && self.consumed.borrow().contains(&n.start_byte())
    }

    /// `block`: `'{' statementList? '}'`.
    pub(super) fn block(&self, n: Node) -> J {
        let parts = ch(n);
        let mut children = vec![self.lit(parts[0])];
        let inner = &parts[1..parts.len().saturating_sub(1)];
        if !inner.is_empty() {
            children.push(self.statement_list(inner));
        }
        if parts.len() > 1 {
            children.push(self.lit(parts[parts.len() - 1]));
        }
        r(self.src, "block", children)
    }
}

// Statement ends: the `;` and the `eos` rule.
impl B<'_, '_> {
    /// `eos` at the end of statement `n`: its `;`, the end of the file, or nothing.
    pub(super) fn eos(&self, n: Node) -> J {
        let last = ch(n).into_iter().last();
        if let Some(semi) = last.filter(|c| self.is_semicolon(*c))
            && !self.consumed.borrow().contains(&semi.start_byte())
        {
            return r(self.src, "eos", vec![self.lit(semi)]);
        }
        self.eos_at(n.end_byte())
    }

    /// An `eos` that matched no `;` at `byte`: the end of the file, or an empty rule.
    pub(super) fn eos_at(&self, byte: usize) -> J {
        let i = self.leaves.partition_point(|&(s, _)| s < byte);
        if i >= self.leaves.len() {
            r(self.src, "eos", vec![J::T(self.src.eof())])
        } else {
            J::empty(self.src, &self.leaves, "eos", byte)
        }
    }

    /// The `;` that ends `n`, if any, as an optional token.
    pub(super) fn semi(&self, n: Node) -> Option<J> {
        ch(n)
            .into_iter()
            .last()
            .filter(|c| self.is_semicolon(*c) && !self.consumed.borrow().contains(&c.start_byte()))
            .map(|c| self.lit(c))
    }

    /// Whether `c` is a `;` of the source, not one a repair put in the parse text (see
    /// `separate_call_from_block` and `insert_semicolons`).
    pub(super) fn is_semicolon(&self, c: Node) -> bool {
        c.kind() == ";" && self.src.text(c) == ";"
    }
}

// Statement dispatch.
impl B<'_, '_> {
    /// `statement`.
    pub(super) fn statement(&self, n: Node) -> J {
        match n.kind() {
            "statement_block" => statement(self.src, self.block(n)),
            "expression_statement" => self.expression_statement(n),
            "lexical_declaration" | "variable_declaration" => {
                statement(self.src, self.variable_statement(n, None))
            }
            "if_statement" => statement(self.src, self.if_statement(n)),
            "for_statement" => statement(self.src, self.for_statement(n)),
            "for_in_statement" => statement(self.src, self.for_in_statement(n)),
            "while_statement" => statement(self.src, self.while_statement(n)),
            "do_statement" => statement(self.src, self.do_statement(n)),
            "return_statement" => statement(self.src, self.keyword_statement(n, "returnStatement")),
            "throw_statement" => statement(self.src, self.keyword_statement(n, "throwStatement")),
            "break_statement" => statement(self.src, self.jump(n, "breakStatement")),
            "continue_statement" => statement(self.src, self.jump(n, "continueStatement")),
            "debugger_statement" => {
                let parts = ch(n);
                statement(self.src, r(self.src,
                    "debuggerStatement",
                    vec![self.lit(parts[0]), self.eos(n)],
                ))
            }
            _ => self.other_statement(n),
        }
    }

    fn other_statement(&self, n: Node) -> J {
        match n.kind() {
            "empty_statement" => statement(self.src, r(self.src, "emptyStatement_", vec![self.lit(n)])),
            "using_declaration" => statement(self.src, self.js_using(n)),
            "labeled_statement" => statement(self.src, self.labelled(n)),
            "switch_statement" => statement(self.src, self.switch_statement(n)),
            "try_statement" => statement(self.src, self.try_statement(n)),
            "with_statement" => statement(self.src, self.with_statement(n)),
            "import_statement" => statement(self.src, self.import_statement(n)),
            "import_alias" => statement(self.src, self.import_equals(n, n)),
            "export_statement" => self.export_statement(n),
            _ => self.declaration_statement(n),
        }
    }

    fn declaration_statement(&self, n: Node) -> J {
        match n.kind() {
            "function_declaration" | "generator_function_declaration" => {
                statement(self.src, self.function_declaration(n, false))
            }
            "function_signature" => statement(self.src, self.function_declaration(n, false)),
            "class_declaration" | "abstract_class_declaration" => {
                statement(self.src, self.class_declaration(n, &[]))
            }
            "interface_declaration" => statement(self.src, self.interface_declaration(n, None)),
            "type_alias_declaration" => statement(self.src, self.type_alias(n, None)),
            "enum_declaration" => statement(self.src, self.enum_declaration(n, &[])),
            "internal_module" | "module" => statement(self.src, self.namespace(n, None)),
            "ambient_declaration" => self.ambient(n),
            "expression" => self.expression_statement(n),
            _ => statement(self.src, self.expression_statement_of(n, None)),
        }
    }

    fn expression_statement(&self, n: Node) -> J {
        let parts = ch(n);
        let Some(e) = parts.first().copied() else {
            return statement(self.src, r(self.src, "expressionStatement", Vec::new()));
        };
        if matches!(e.kind(), "internal_module" | "module") {
            return statement(self.src, self.namespace(e, None));
        }
        if self.ts()
            && e.kind() == "assignment_expression"
            && let Some(left) =
            field(e, "left").filter(|l| matches!(l.kind(), "array_pattern" | "object_pattern"))
        {
            return statement(self.src, self.binding_statement(n, e, left));
        }
        if let Some(using) = self.using_declaration(n, e) {
            return statement(self.src, using);
        }
        if self.ts() && e.kind() == "yield_expression" {
            // `yield x;` is a statement of its own.
            return statement(self.src, self.yield_as_statement(n, e));
        }
        statement(self.src, self.expression_statement_of(e, Some(n)))
    }

    /// `using x = a, y = b;` and `await using x = a;`, which tree-sitter reads as an assignment
    /// that starts with `using`: `usingDeclaration`.
    fn using_declaration(&self, stmt: Node, e: Node) -> Option<J> {
        let (awaited, inner) = if e.kind() == "await_expression" {
            (ch(e).first().copied(), named(e).first().copied()?)
        } else {
            (None, e)
        };
        let assignments = if inner.kind() == "sequence_expression" {
            named(inner)
        } else {
            vec![inner]
        };
        let first = assignments.first()?;
        let using = first
            .child(0)
            .filter(|c| c.kind() == "using" && first.kind() == "assignment_expression")?;
        if !assignments
            .iter()
            .all(|a| a.kind() == "assignment_expression")
        {
            return None;
        }
        let mut children = Vec::new();
        children.extend(awaited.map(|a| self.lit(a)));
        children.push(self.lit(using));
        let mut list = Vec::new();
        for c in ch(inner) {
            if c.kind() == "," && inner.kind() == "sequence_expression" {
                list.push(self.lit(c));
            }
        }
        let mut declarations = Vec::new();
        for a in &assignments {
            let mut vd = Vec::new();
            if let Some(left) = field(*a, "left") {
                vd.push(self.identifier_or_keyword(left));
            }
            if let Some(eq) = ch(*a).into_iter().find(|c| c.kind() == "=") {
                vd.push(self.lit(eq));
            }
            if let Some(right) = field(*a, "right") {
                vd.push(self.expr(right));
            }
            declarations.push(r(self.src, "variableDeclaration", vd));
        }
        let mut commas = list.into_iter();
        let mut joined = Vec::new();
        for (i, d) in declarations.into_iter().enumerate() {
            if i > 0 {
                joined.extend(commas.next());
            }
            joined.push(d);
        }
        children.push(r(self.src, "variableDeclarationList", joined));
        children.push(self.eos(stmt));
        Some(r(self.src, "usingDeclaration", children))
    }

    /// `usingDeclaration` of JavaScript: `Await? identifier variableDeclaration (',' ...)* eos`.
    fn js_using(&self, n: Node) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "await" | "," => children.push(self.lit(c)),
                "using" => children.push(r(self.src,
                    "identifier",
                    vec![self.tk("Identifier", c.start_byte(), c.end_byte())],
                )),
                "variable_declarator" => children.push(self.variable_declaration(c)),
                _ => {}
            }
        }
        children.push(self.eos(n));
        r(self.src, "usingDeclaration", children)
    }

    /// `[a, b] = c;`: the first alternative of `variableStatement`.
    fn binding_statement(&self, stmt: Node, e: Node, left: Node) -> J {
        let pattern = if left.kind() == "array_pattern" {
            self.array_literal(left)
        } else {
            self.object_literal(left)
        };
        let mut children = vec![r(self.src, "bindingPattern", vec![pattern])];
        let mut init = Vec::new();
        if let Some(eq) = ch(e).into_iter().find(|c| c.kind() == "=") {
            init.push(self.lit(eq));
        }
        if let Some(v) = field(e, "right") {
            init.push(self.expr(v));
        }
        children.push(r(self.src, "initializer", init));
        children.extend(self.semi(stmt));
        r(self.src, "variableStatement", children)
    }

    fn expression_statement_of(&self, e: Node, stmt: Option<Node>) -> J {
        let mut children = vec![self.seq(e)];
        let holder = stmt.unwrap_or(e);
        if self.ts() {
            children.extend(self.semi(holder));
        } else {
            children.push(self.eos(holder));
        }
        r(self.src, "expressionStatement", children)
    }

    fn yield_as_statement(&self, stmt: Node, e: Node) -> J {
        let parts = ch(e);
        let (mut children, i) = self.yield_keyword(&parts);
        if let Some(x) = parts.get(i).filter(|c| c.is_named()) {
            children.push(self.seq(*x));
        }
        children.push(self.eos(stmt));
        r(self.src, "yieldStatement", children)
    }
}

// Variable declarations.
impl B<'_, '_> {
    /// `variableStatement`. `declare` is the `declare` of an ambient declaration.
    pub(super) fn variable_statement(&self, n: Node, declare: Option<Node>) -> J {
        let parts = ch(n);
        let modifier = parts
            .iter()
            .find(|c| matches!(c.kind(), "var" | "let" | "const"))
            .copied();
        let mut children = Vec::new();
        if let Some(d) = declare {
            children.push(self.lit(d));
        }
        let mut list = Vec::new();
        if !self.ts() {
            if let Some(m) = modifier {
                list.push(self.var_modifier(m));
            }
        } else if let Some(m) = modifier {
            children.push(self.var_modifier(m));
        }
        for c in &parts {
            match c.kind() {
                "," => list.push(self.lit(*c)),
                "variable_declarator" => list.push(self.variable_declaration(*c)),
                _ => {}
            }
        }
        children.push(r(self.src, "variableDeclarationList", list));
        if self.ts() {
            children.extend(self.semi(n));
        } else {
            children.push(self.eos(n));
        }
        r(self.src, "variableStatement", children)
    }

    /// `varModifier`.
    pub(super) fn var_modifier(&self, m: Node) -> J {
        if !self.ts() && m.kind() == "let" {
            let kind = if self.strict_words.contains(&m.start_byte()) {
                "StrictLet"
            } else {
                "NonStrictLet"
            };
            return r(self.src,
                "varModifier",
                vec![r(self.src, "let_", vec![self.tk(kind, m.start_byte(), m.end_byte())])],
            );
        }
        r(self.src, "varModifier", vec![self.lit(m)])
    }

    /// `variableDeclaration`.
    pub(super) fn variable_declaration(&self, n: Node) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "!" | "=" => children.push(self.lit(c)),
                "type_annotation" => children.push(self.type_annotation(c)),
                _ if field(n, "name") == Some(c) => children.push(self.declaration_name(c)),
                _ if field(n, "value") == Some(c) => children.extend(self.declaration_value(c)),
                _ => {}
            }
        }
        r(self.src, "variableDeclaration", children)
    }

    fn declaration_name(&self, c: Node) -> J {
        if !self.ts() {
            return self.assignable(c);
        }
        match c.kind() {
            "array_pattern" => self.array_literal(c),
            "object_pattern" => self.object_literal(c),
            _ => self.identifier_or_keyword(c),
        }
    }

    fn declaration_value(&self, c: Node) -> Vec<J> {
        // `= <T>(x: T) => x`: the rule takes the type parameters itself.
        if self.ts() && c.kind() == "arrow_function" && field(c, "type_parameters").is_some() {
            let mut out: Vec<J> = field(c, "type_parameters").map(|tp| self.type_parameters(tp)).into_iter().collect();
            out.push(r(self.src,
                "singleExpression",
                vec![self.anonymous_function_without_type_parameters(c)],
            ));
            return out;
        }
        match self.ts().then(|| leading_cast(c)).flatten() {
            Some(cast) => self.cast_initializer(c, cast),
            None => vec![self.expr(c)],
        }
    }

    /// `= <T>value`: when every type of the cast is a plain name the rule reads it as its type
    /// parameters, and the expression after it whole.
    fn cast_initializer(&self, value: Node, cast: Node) -> Vec<J> {
        let mut items = std::collections::VecDeque::new();
        self.flat(value, &mut items);
        items.pop_front();
        let parts = ch(ch(cast)[0]);
        let mut list = Vec::new();
        for c in &parts[1..parts.len() - 1] {
            if c.kind() == "," {
                list.push(self.lit(*c));
            } else {
                let word = self.word(c.start_byte(), c.end_byte());
                list.push(r(self.src, "typeParameter", vec![r(self.src, "identifier", vec![word])]));
            }
        }
        let parameters = r(self.src,
            "typeParameters",
            vec![
                self.lit(parts[0]),
                r(self.src, "typeParameterList", list),
                self.lit(parts[parts.len() - 1]),
            ],
        );
        vec![parameters, self.climb_all(&mut items)]
    }
}

// Conditions and loops.
impl B<'_, '_> {
    fn if_statement(&self, n: Node) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "if" => children.push(self.lit(c)),
                "parenthesized_expression" => children.extend(self.paren_seq(c)),
                "else_clause" => {
                    let parts = ch(c);
                    children.push(self.lit(parts[0]));
                    if let Some(s) = parts.get(1) {
                        children.push(self.statement(*s));
                    }
                }
                _ if c.is_named() => children.push(self.statement(c)),
                _ => {}
            }
        }
        r(self.src, "ifStatement", children)
    }

    /// `'(' expressionSequence ')'` of a statement header.
    pub(super) fn paren_seq(&self, n: Node) -> Vec<J> {
        let mut v = Vec::new();
        for c in ch(n) {
            if c.is_named() {
                v.push(self.seq(c));
            } else {
                v.push(self.lit(c));
            }
        }
        v
    }

    fn while_statement(&self, n: Node) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "while" => children.push(self.lit(c)),
                "parenthesized_expression" => children.extend(self.paren_seq(c)),
                _ if c.is_named() => children.push(self.statement(c)),
                _ => {}
            }
        }
        r(self.src, "iterationStatement", children)
    }

    fn do_statement(&self, n: Node) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "do" | "while" => children.push(self.lit(c)),
                "parenthesized_expression" => children.extend(self.paren_seq(c)),
                ";" => {}
                _ if c.is_named() => children.push(self.statement(c)),
                _ => {}
            }
        }
        children.push(self.eos(n));
        r(self.src, "iterationStatement", children)
    }

    fn for_statement(&self, n: Node) -> J {
        let mut children = Vec::new();
        let init = field(n, "initializer");
        for c in ch(n) {
            match c.kind() {
                "for" | "(" | ")" | ";" | "empty_statement" => children.push(self.lit(c)),
                "lexical_declaration" | "variable_declaration" if Some(c) == init => {
                    children.push(self.for_declarations(c));
                    if let Some(semi) = ch(c).into_iter().last().filter(|x| x.kind() == ";") {
                        children.push(self.lit(semi));
                    }
                }
                "expression_statement" => {
                    let parts = ch(c);
                    if let Some(e) = parts.first().filter(|x| x.is_named()) {
                        children.push(self.seq(*e));
                    }
                    if let Some(semi) = parts.last().filter(|x| x.kind() == ";") {
                        children.push(self.lit(*semi));
                    }
                }
                _ if field(n, "body") == Some(c) => children.push(self.statement(c)),
                _ if c.is_named() => children.push(self.seq(c)),
                _ => {}
            }
        }
        r(self.src, "iterationStatement", children)
    }

    /// The declarations of a classic for loop: `forVariableDeclarationList` (TypeScript) or
    /// `variableDeclarationList` (JavaScript).
    fn for_declarations(&self, n: Node) -> J {
        let mut list = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "var" | "let" | "const" => list.push(self.var_modifier(c)),
                "," => list.push(self.lit(c)),
                "variable_declarator" => list.push(self.variable_declaration(c)),
                _ => {}
            }
        }
        r(self.src,
            if self.ts() {
                "forVariableDeclarationList"
            } else {
                "variableDeclarationList"
            },
            list,
        )
    }

    fn for_in_statement(&self, n: Node) -> J {
        let mut children = Vec::new();
        let kind = field(n, "kind");
        let left = field(n, "left");
        for c in ch(n) {
            match c.kind() {
                "for" | "(" | ")" | "await" | "in" | "of" => children.push(self.lit(c)),
                _ if Some(c) == kind => {}
                _ if Some(c) == left => children.push(self.for_in_left(c, kind)),
                _ if field(n, "body") == Some(c) => children.push(self.statement(c)),
                _ if field(n, "right") == Some(c) => children.push(self.seq(c)),
                _ => {}
            }
        }
        r(self.src, "iterationStatement", children)
    }

    /// The binding before `in` or `of`, after its optional `const`, `let` or `var`.
    fn for_in_left(&self, c: Node, kind: Option<Node>) -> J {
        let Some(k) = kind else {
            return self.pattern_expr_or_target(c);
        };
        if self.ts() && names_only(c) {
            return self.keyword_index(k, c);
        }
        let decl_name = match c.kind() {
            _ if !self.ts() => self.assignable(c),
            "array_pattern" => self.array_literal(c),
            "object_pattern" => self.object_literal(c),
            _ => self.identifier_or_keyword(c),
        };
        r(self.src,
            "singleVariableDeclaration",
            vec![self.var_modifier(k), r(self.src, "variableDeclaration", vec![decl_name])],
        )
    }

    /// `const [a, b]` before `of` or `in` in TypeScript: the ANTLR grammar tries the expression
    /// first, and reads the keyword indexed by the names, `singleExpression '[' expressionSequence
    /// ']'`.
    fn keyword_index(&self, keyword: Node, pattern: Node) -> J {
        let mut children = vec![r(self.src, "singleExpression", vec![self.identifier_name(keyword)])];
        let mut names = Vec::new();
        for c in ch(pattern) {
            match c.kind() {
                "[" | "]" if !names.is_empty() => {
                    children.push(r(self.src, "expressionSequence", std::mem::take(&mut names)));
                    children.push(self.lit(c));
                }
                "[" | "]" => children.push(self.lit(c)),
                "," => names.push(self.lit(c)),
                _ => names.push(r(self.src, "singleExpression", vec![self.identifier_name(c)])),
            }
        }
        r(self.src, "singleExpression", children)
    }

    fn pattern_expr_or_target(&self, n: Node) -> J {
        match n.kind() {
            "array_pattern" => r(self.src, "singleExpression", vec![self.array_literal(n)]),
            "object_pattern" => r(self.src, "singleExpression", vec![self.object_literal(n)]),
            _ => self.expr(n),
        }
    }
}

// Jumps, switch, try and with.
impl B<'_, '_> {
    /// `return`, `throw`: a keyword, an optional expression sequence and `eos`.
    fn keyword_statement(&self, n: Node, kind: &'static str) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                ";" => {}
                _ if c.is_named() => children.push(self.seq(c)),
                _ => children.push(self.lit(c)),
            }
        }
        children.push(self.eos(n));
        r(self.src, kind, children)
    }

    fn jump(&self, n: Node, kind: &'static str) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                ";" => {}
                "statement_identifier" => children.push(self.identifier(c)),
                _ => children.push(self.lit(c)),
            }
        }
        children.push(self.eos(n));
        r(self.src, kind, children)
    }

    fn labelled(&self, n: Node) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                ":" => children.push(self.lit(c)),
                "statement_identifier" => children.push(self.identifier(c)),
                _ if c.is_named() => children.push(self.statement(c)),
                _ => {}
            }
        }
        r(self.src, "labelledStatement", children)
    }

    fn switch_statement(&self, n: Node) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "switch" => children.push(self.lit(c)),
                "parenthesized_expression" => children.extend(self.paren_seq(c)),
                "switch_body" => children.push(self.case_block(c)),
                _ => {}
            }
        }
        r(self.src, "switchStatement", children)
    }

    fn case_block(&self, n: Node) -> J {
        let parts = ch(n);
        let mut children = vec![self.lit(parts[0])];
        let mut clauses = Vec::new();
        for c in &parts[1..parts.len() - 1] {
            if c.kind() == "switch_default" {
                if !clauses.is_empty() {
                    children.push(r(self.src, "caseClauses", std::mem::take(&mut clauses)));
                }
                children.push(self.case_clause(*c, "defaultClause"));
            } else {
                clauses.push(self.case_clause(*c, "caseClause"));
            }
        }
        if !clauses.is_empty() {
            children.push(r(self.src, "caseClauses", clauses));
        }
        children.push(self.lit(parts[parts.len() - 1]));
        r(self.src, "caseBlock", children)
    }

    fn case_clause(&self, n: Node, kind: &'static str) -> J {
        let mut children = Vec::new();
        let mut body = Vec::new();
        let value = field(n, "value");
        let mut seen_colon = false;
        for c in ch(n) {
            match c.kind() {
                "case" | "default" => children.push(self.lit(c)),
                ":" if !seen_colon => {
                    seen_colon = true;
                    children.push(self.lit(c));
                }
                _ if Some(c) == value => children.push(self.seq(c)),
                _ if seen_colon => body.push(c),
                _ => {}
            }
        }
        if !body.is_empty() {
            children.push(self.statement_list(&body));
        }
        r(self.src, kind, children)
    }

    fn try_statement(&self, n: Node) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "try" => children.push(self.lit(c)),
                "statement_block" => children.push(self.block(c)),
                "catch_clause" => children.push(self.catch_production(c)),
                "finally_clause" => {
                    let parts = ch(c);
                    let mut f = vec![self.lit(parts[0])];
                    if let Some(b) = parts.get(1) {
                        f.push(self.block(*b));
                    }
                    children.push(r(self.src, "finallyProduction", f));
                }
                _ => {}
            }
        }
        r(self.src, "tryStatement", children)
    }

    fn catch_production(&self, n: Node) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "catch" | "(" | ")" => children.push(self.lit(c)),
                "statement_block" => children.push(self.block(c)),
                "type_annotation" => children.push(self.type_annotation(c)),
                _ if field(n, "parameter") == Some(c) => children.push(if self.ts() {
                    match c.kind() {
                        "array_pattern" => self.array_literal(c),
                        "object_pattern" => self.object_literal(c),
                        _ => self.identifier(c),
                    }
                } else {
                    self.assignable(c)
                }),
                _ => {}
            }
        }
        r(self.src, "catchProduction", children)
    }

    fn with_statement(&self, n: Node) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "with" => children.push(self.lit(c)),
                "parenthesized_expression" => children.extend(self.paren_seq(c)),
                _ if c.is_named() => children.push(self.statement(c)),
                _ => {}
            }
        }
        r(self.src, "withStatement", children)
    }
}

/// The `type_assertion` that starts `value`, when each of its types is a plain name.
fn leading_cast(value: Node) -> Option<Node> {
    let mut n = value;
    while n.kind() != "type_assertion" {
        n = n
            .child(0)
            .filter(|c| c.start_byte() == value.start_byte() && c.is_named())?;
    }
    let arguments = ch(n)[0];
    ch(arguments)
        .iter()
        .filter(|c| !matches!(c.kind(), "<" | ">" | ","))
        .all(|c| matches!(c.kind(), "type_identifier" | "predefined_type"))
        .then_some(n)
}

/// Whether `pattern` is an array pattern of one or more plain names, with no hole and no trailing
/// comma.
fn names_only(pattern: Node) -> bool {
    let parts = ch(pattern);
    pattern.kind() == "array_pattern"
        && parts.len() > 2
        && parts.len() % 2 == 1
        && parts[1..parts.len() - 1].iter().enumerate().all(|(i, c)| {
            if i % 2 == 0 {
                c.kind() == "identifier"
            } else {
                c.kind() == ","
            }
        })
}
