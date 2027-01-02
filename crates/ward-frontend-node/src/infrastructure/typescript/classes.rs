//! Classes and their members.

use super::builder::{B, ch, field};
use super::node::{J, r};
use tree_sitter::Node;

// Class declarations and expressions.
impl B<'_, '_> {
    /// `classDeclaration` with the decorators that stand before it.
    pub(super) fn class_declaration(&self, n: Node, decorators: &[Node]) -> J {
        self.class_declaration_with(n, decorators, None, None)
    }

    /// `declare class ...`.
    pub(super) fn class_declaration_declared(&self, n: Node, declare: Node) -> J {
        let mut c = self.class_declaration_with(n, &[], None, None);
        if let J::R(_, children) = &mut c {
            let at = children
                .iter()
                .position(|j| !matches!(j, J::R("decoratorList", _)))
                .unwrap_or(0);
            children.insert(at, self.lit(declare));
        }
        c
    }

    /// `classDeclaration`, with the `export` and `default` of a decorated export.
    pub(super) fn class_declaration_with(
        &self,
        n: Node,
        outer: &[Node],
        export: Option<Node>,
        default: Option<Node>,
    ) -> J {
        let mut decorators: Vec<J> = outer.iter().map(|d| self.decorator(*d)).collect();
        let mut children = Vec::new();
        let mut heritage = Vec::new();
        let mut has_heritage = false;
        let mut head_done = false;
        for c in ch(n) {
            match c.kind() {
                "decorator" => decorators.push(self.decorator(c)),
                "abstract" | "declare" | "class" => {
                    if !head_done {
                        head_done = true;
                        if !decorators.is_empty() {
                            children.push(r(self.src, "decoratorList", std::mem::take(&mut decorators)));
                        }
                        children.extend(export.map(|e| self.lit(e)));
                        children.extend(default.map(|d| self.lit(d)));
                    }
                    children.push(self.lit(c));
                }
                "type_parameters" => children.push(self.type_parameters(c)),
                "class_heritage" => {
                    has_heritage = true;
                    heritage = self.class_heritage(c);
                }
                "class_body" => {
                    if self.ts() {
                        if has_heritage {
                            children.push(r(self.src, "classHeritage", std::mem::take(&mut heritage)));
                        } else {
                            children.push(J::empty(self.src, &self.leaves, "classHeritage", c.start_byte()));
                        }
                        children.push(self.class_tail(c, Vec::new()));
                    } else {
                        children.push(self.class_tail(c, std::mem::take(&mut heritage)));
                    }
                }
                _ if field(n, "name") == Some(c) => children.push(self.identifier(c)),
                _ => {}
            }
        }
        r(self.src, "classDeclaration", children)
    }

    /// The children of `ClassExpression`.
    pub(super) fn class_expression(&self, n: Node) -> Vec<J> {
        let decl = self.class_declaration(n, &[]);
        match decl {
            // The parse text hid the `abstract` of `export default abstract class {}`.
            J::R(_, children) => self
                .hidden_before(n, "abstract")
                .into_iter()
                .chain(children)
                .filter(|c| !matches!(c, J::R("decoratorList", _)))
                .collect(),
            other => vec![other],
        }
    }
}

// Class heritage.
impl B<'_, '_> {
    fn class_heritage(&self, n: Node) -> Vec<J> {
        let mut out = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "extends_clause" => out.extend(self.extends_clause(c)),
                "implements_clause" => out.push(self.implements_clause(c)),
                _ if !self.ts() && c.is_named() => out.push(self.expr(c)),
                "extends" if !self.ts() => out.push(self.lit(c)),
                _ => {}
            }
        }
        out
    }

    fn extends_clause(&self, c: Node) -> Vec<J> {
        let parts = ch(c);
        if !self.ts() {
            let mut out = vec![self.lit(parts[0])];
            out.extend(field(c, "value").or_else(|| parts.get(1).copied()).map(|v| self.expr(v)));
            return out;
        }
        let mut ext = vec![self.lit(parts[0])];
        if let Some(v) = field(c, "value") {
            ext.push(if is_type_name(v) {
                let mut tr = vec![r(self.src, "typeName", vec![self.heritage_name(v)])];
                tr.extend(field(c, "type_arguments").map(|t| self.heritage_generic(t)));
                r(self.src, "typeReference", tr)
            } else {
                self.expr(v)
            });
        }
        vec![r(self.src, "classExtendsClause", ext)]
    }

    fn implements_clause(&self, c: Node) -> J {
        let mut imp = Vec::new();
        let mut list = Vec::new();
        for p in ch(c) {
            match p.kind() {
                "implements" => imp.push(self.lit(p)),
                "," => list.push(self.lit(p)),
                _ => list.push(self.type_reference(p)),
            }
        }
        imp.push(r(self.src, "classOrInterfaceTypeList", list));
        r(self.src, "implementsClause", imp)
    }

    fn heritage_name(&self, n: Node) -> J {
        if n.kind() == "member_expression" {
            self.namespace_name(n)
        } else {
            self.identifier(n)
        }
    }

    fn heritage_generic(&self, n: Node) -> J {
        let reference = self.type_arguments(n);
        match reference {
            J::R(_, children) => {
                let mut fixed = Vec::new();
                for c in children {
                    fixed.push(c);
                }
                r(self.src, "typeGeneric", fixed)
            }
            other => other,
        }
    }
}

// Class members.
impl B<'_, '_> {
    /// `classTail`: TypeScript `'{' classElement* '}'`; JavaScript puts `extends` in it.
    fn class_tail(&self, body: Node, mut children: Vec<J>) -> J {
        // A `;` that a repair put in the parse text is no member.
        let parts: Vec<Node> = ch(body).into_iter().filter(|c| c.kind() != ";" || self.is_semicolon(*c)).collect();
        let mut decorators: Vec<J> = Vec::new();
        let mut skip_semi = std::collections::HashSet::new();
        for (i, c) in parts.iter().enumerate() {
            match c.kind() {
                "{" | "}" => children.push(self.lit(*c)),
                "decorator" => decorators.push(self.decorator(*c)),
                ";" => {
                    if !skip_semi.contains(&i) {
                        let empty = r(self.src, "emptyStatement_", vec![self.lit(*c)]);
                        if self.ts() {
                            children.push(r(self.src, "classElement", vec![r(self.src, "statement", vec![empty])]));
                        } else {
                            children.push(r(self.src, "classElement", vec![empty]));
                        }
                    }
                }
                _ => {
                    let next_semi = parts.get(i + 1).filter(|x| x.kind() == ";").copied();
                    let (element, used) =
                        self.class_element(*c, std::mem::take(&mut decorators), next_semi);
                    if used {
                        skip_semi.insert(i + 1);
                    }
                    children.push(element);
                }
            }
        }
        r(self.src, "classTail", children)
    }

    /// One `classElement`; reports whether it took the `;` after it.
    fn class_element(&self, n: Node, decorators: Vec<J>, semi: Option<Node>) -> (J, bool) {
        if !self.ts() {
            return self.js_class_element(n, decorators, semi);
        }
        let mut decorators = decorators;
        for c in ch(n) {
            if c.kind() == "decorator" {
                decorators.push(self.decorator(c));
            }
        }
        let mut children = Vec::new();
        if !decorators.is_empty() {
            children.push(r(self.src, "decoratorList", decorators));
        }
        match n.kind() {
            "class_static_block" => {
                let parts = ch(n);
                let mut v = vec![self.static_name(parts[0])];
                if let Some(b) = parts.get(1) {
                    v.push(self.block(*b));
                }
                (r(self.src, "classElement", v), false)
            }
            "index_signature" => {
                let (eos, used) = self.member_eos(n, semi);
                let mut member: Vec<J> = self.hidden_before(n, "static").into_iter().collect();
                member.extend([self.index_signature(n), eos]);
                (r(self.src, "classElement", vec![r(self.src, "indexMemberDeclaration", member)]), used)
            }
            "method_definition" | "method_signature" if self.is_constructor(n) => {
                let mut ctor = self.constructor(n);
                let mut used = false;
                if n.kind() == "method_signature"
                    && let (Some(s), J::R(_, children)) = (semi, &mut ctor)
                {
                    children.push(self.lit(s));
                    used = true;
                }
                (r(self.src, "classElement", vec![ctor]), used)
            }
            "method_definition" | "method_signature" | "abstract_method_signature" => {
                let (member, used) = self.method_member(n, semi);
                children.push(member);
                (r(self.src, "classElement", children), used)
            }
            "public_field_definition" | "field_definition" => {
                let (member, used) = self.field_member(n, semi);
                children.push(member);
                (r(self.src, "classElement", children), used)
            }
            _ => (r(self.src, "classElement", vec![self.statement(n)]), false),
        }
    }

    fn is_constructor(&self, n: Node) -> bool {
        field(n, "name").is_some_and(|name| self.src.text(name) == "constructor")
            && !ch(n).iter().any(|c| matches!(c.kind(), "get" | "set"))
    }

    /// `constructorDeclaration`.
    fn constructor(&self, n: Node) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "accessibility_modifier" => {
                    children.push(r(self.src, "accessibilityModifier", vec![self.lit(ch(c)[0])]));
                }
                "formal_parameters" => children.extend(self.formal_parameters(c)),
                "statement_block" => children.extend(self.function_body(c)),
                _ if field(n, "name") == Some(c) => {
                    children.push(self.tk("'constructor'", c.start_byte(), c.end_byte()));
                }
                _ => {}
            }
        }
        r(self.src, "constructorDeclaration", children)
    }

    /// The `eos` of a member: the `;` after it in the class body, or an empty or end-of-file one.
    fn member_eos(&self, n: Node, semi: Option<Node>) -> (J, bool) {
        if let Some(own) = ch(n).into_iter().last().filter(|c| c.kind() == ";") {
            return (r(self.src, "eos", vec![self.lit(own)]), false);
        }
        match semi {
            Some(s) => (r(self.src, "eos", vec![self.lit(s)]), true),
            None => (self.eos_at(n.end_byte()), false),
        }
    }

    /// `propertyMemberBase`: the modifiers, or an empty rule before the name.
    fn member_base(&self, n: Node) -> J {
        self.member_base_with(n, None)
    }

    /// `propertyMemberBase`, ending with the `accessor` that tree-sitter read as the name.
    fn member_base_with(&self, n: Node, accessor: Option<Node>) -> J {
        let mut tokens = Vec::new();
        let mut first_other = n.start_byte();
        for c in ch(n) {
            match c.kind() {
                "accessibility_modifier" => {
                    tokens.push(r(self.src, "accessibilityModifier", vec![self.lit(ch(c)[0])]));
                }
                "override_modifier" => tokens.push(r(self.src, "overrideModifier", vec![self.lit(c)])),
                "accessor" => tokens.push(r(self.src, "accessorModifier", vec![self.lit(c)])),
                "declare" | "abstract" | "static" | "async" | "readonly" => {
                    tokens.push(self.lit(c));
                }
                "decorator" => {}
                _ => {
                    first_other = c.start_byte();
                    break;
                }
            }
        }
        if let Some(a) = accessor {
            let word = self.tk("'accessor'", a.start_byte(), a.end_byte());
            tokens.push(r(self.src, "accessorModifier", vec![word]));
        }
        if tokens.is_empty() {
            J::empty(self.src, &self.leaves, "propertyMemberBase", first_other)
        } else {
            r(self.src, "propertyMemberBase", tokens)
        }
    }

    fn method_member(&self, n: Node, semi: Option<Node>) -> (J, bool) {
        let mut children = vec![self.member_base(n)];
        let parts = ch(n);
        if let Some(acc) = parts.iter().find(|c| matches!(c.kind(), "get" | "set")) {
            let has_body = parts.iter().any(|c| c.kind() == "statement_block");
            if has_body {
                children.push(self.accessor(n, *acc));
                return (r(self.src, "propertyMemberDeclaration", children), false);
            }
            // An accessor signature: `abstract get x(): T;`.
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
            children.push(self.call_signature(n));
            let (eos, used) = self.member_eos(n, semi);
            if let J::R(_, e) = eos {
                children.extend(e.into_iter().filter(|x| matches!(x, J::T(_))));
            }
            return (r(self.src, "propertyMemberDeclaration", children), used);
        }
        let mut body = None;
        for c in &parts {
            match c.kind() {
                "*" | "?" => children.push(self.lit(*c)),
                "statement_block" => body = Some(*c),
                _ if field(n, "name") == Some(*c) => {
                    if c.kind() == "private_property_identifier" {
                        children.push(self.private_identifier(*c));
                    } else {
                        children.push(self.property_name(*c));
                    }
                }
                _ => {}
            }
        }
        children.push(self.call_signature(n));
        let mut used = false;
        match body {
            Some(b) => children.extend(self.function_body(b)),
            None => {
                let (eos, u) = self.member_eos(n, semi);
                used = u;
                children.push(eos);
            }
        }
        (r(self.src, "propertyMemberDeclaration", children), used)
    }

    fn field_member(&self, n: Node, semi: Option<Node>) -> (J, bool) {
        let gap = accessor_gap(n, self.src.text);
        let mut children = vec![self.member_base_with(n, gap.map(|(accessor, _)| accessor))];
        if let Some((_, name)) = gap {
            children.push(self.property_name(name));
        }
        for c in ch(n) {
            match c.kind() {
                "?" | "!" => children.push(self.lit(c)),
                "type_annotation" => children.push(self.type_annotation(c)),
                "=" => {}
                _ if gap.is_some_and(|(accessor, _)| accessor == c) => {}
                _ if field(n, "name") == Some(c) || field(n, "property") == Some(c) => {
                    if c.kind() == "private_property_identifier" {
                        children.push(self.private_identifier(c));
                    } else {
                        children.push(self.property_name(c));
                    }
                }
                _ if field(n, "value") == Some(c) => children.push(self.initializer(n, c)),
                _ => {}
            }
        }
        let (eos, used) = self.member_eos(n, semi);
        children.push(eos);
        (r(self.src, "propertyMemberDeclaration", children), used)
    }
}

// JavaScript class elements.
impl B<'_, '_> {
    /// `initializer`: the `=` of `n`, when it has one, and the value `value`.
    pub(super) fn initializer(&self, n: Node, value: Node) -> J {
        let mut init = Vec::new();
        if let Some(eq) = ch(n).into_iter().find(|x| x.kind() == "=") {
            init.push(self.lit(eq));
        }
        init.push(self.expr(value));
        r(self.src, "initializer", init)
    }

    /// One `classElement` of a JavaScript class; a `;` after a field ends it and is its last child.
    fn js_class_element(&self, n: Node, decorators: Vec<J>, semi: Option<Node>) -> (J, bool) {
        let mut decorators = decorators;
        decorators.extend(ch(n).into_iter().filter(|c| c.kind() == "decorator").map(|c| self.decorator(c)));
        let mut children = Vec::new();
        let mut used = false;
        if !decorators.is_empty() {
            children.push(r(self.src, "decoratorList", decorators));
        }
        let element = match n.kind() {
            "class_static_block" => {
                let parts = ch(n);
                let mut v = vec![self.static_name(parts[0])];
                v.extend(parts.get(1).map(|b| self.block(*b)));
                v
            }
            "method_definition" => {
                children.extend(self.js_static_word(n));
                children.push(self.method_definition(n));
                children
            }
            "field_definition" => {
                children.extend(self.js_static_word(n));
                children.push(self.js_field_definition(n));
                if let Some(end) = semi {
                    children.push(self.lit(end));
                    used = true;
                }
                children
            }
            _ => vec![self.statement(n)],
        };
        (r(self.src, "classElement", element), used)
    }

    /// The lexer reads `static` as an `Identifier` outside strict code.
    fn js_static_word(&self, n: Node) -> Option<J> {
        ch(n).iter().find(|c| c.kind() == "static").map(|s| self.static_name(*s))
    }

    fn js_field_definition(&self, n: Node) -> J {
        let parts = ch(n);
        let mut f = Vec::new();
        if let Some(a) = parts.iter().find(|c| c.kind() == "accessor") {
            f.push(r(self.src, "accessorModifier", vec![self.identifier(*a)]));
        }
        let gap = accessor_gap(n, self.src.text);
        if let Some((accessor, name)) = gap {
            let word = self.tk("Identifier", accessor.start_byte(), accessor.end_byte());
            f.push(r(self.src, "accessorModifier", vec![r(self.src, "identifier", vec![word])]));
            f.push(self.class_element_name(name));
        }
        for c in &parts {
            if field(n, "property") == Some(*c) && gap.is_none() {
                f.push(self.class_element_name(*c));
            } else if field(n, "value") == Some(*c) {
                let mut init = Vec::new();
                init.extend(ch(n).into_iter().find(|x| x.kind() == "=").map(|eq| self.lit(eq)));
                init.push(self.expr(*c));
                f.push(r(self.src, "initializer", init));
            }
        }
        r(self.src, "fieldDefinition", f)
    }

    /// `static` in a JavaScript class: the lexer reads it as an `Identifier` outside strict code.
    fn static_name(&self, n: Node) -> J {
        if self.ts() || self.strict_words.contains(&n.start_byte()) {
            return self.lit(n);
        }
        r(self.src,
            "identifier",
            vec![self.tk("Identifier", n.start_byte(), n.end_byte())],
        )
    }

    /// `methodDefinition` of a JavaScript class.
    fn method_definition(&self, n: Node) -> J {
        let parts = ch(n);
        let mut children = Vec::new();
        if let Some(acc) = parts.iter().find(|c| matches!(c.kind(), "get" | "set")) {
            let get = acc.kind() == "get";
            let mut head = vec![self.identifier(*acc)];
            if let Some(name) = field(n, "name") {
                head.push(self.class_element_name(name));
            }
            if let Some(star) = parts.iter().find(|c| c.kind() == "*") {
                children.push(self.lit(*star));
            }
            children.push(r(self.src, if get { "getter" } else { "setter" }, head));
            for c in &parts {
                match c.kind() {
                    "formal_parameters" => children.extend(self.formal_parameters(*c)),
                    "statement_block" => children.push(self.js_function_body(*c)),
                    _ => {}
                }
            }
            return r(self.src, "methodDefinition", children);
        }
        for c in &parts {
            match c.kind() {
                "async" | "*" => children.push(self.lit(*c)),
                "formal_parameters" => children.extend(self.formal_parameters(*c)),
                "statement_block" => children.push(self.js_function_body(*c)),
                _ if field(n, "name") == Some(*c) => children.push(self.class_element_name(*c)),
                _ => {}
            }
        }
        r(self.src, "methodDefinition", children)
    }
}

fn is_type_name(n: Node) -> bool {
    match n.kind() {
        "identifier" => true,
        "member_expression" => {
            field(n, "optional_chain").is_none()
                && field(n, "object").is_some_and(is_type_name)
                && field(n, "property").is_some_and(|p| p.kind() == "property_identifier")
        }
        _ => false,
    }
}

/// `accessor x` where the grammar knows no `accessor` (JavaScript, and TypeScript after `static`):
/// tree-sitter takes `accessor` as the field name and reports an error at the real one. The
/// `accessor` node and the name.
pub(super) fn accessor_gap<'t>(n: Node<'t>, text: &str) -> Option<(Node<'t>, Node<'t>)> {
    let name = n
        .child_by_field_name("name")
        .or_else(|| n.child_by_field_name("property"))?;
    let error = name
        .next_sibling()
        .filter(|e| e.is_error() && e.named_child_count() == 1)?;
    let real = error.named_child(0).filter(|c| c.kind() == "identifier")?;
    (text.get(name.start_byte()..name.end_byte()) == Some("accessor")).then_some((name, real))
}
