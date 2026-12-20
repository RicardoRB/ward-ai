//! Functions, parameters, object literal members and property names.

use super::builder::{B, ch, field};
use super::node::{J, SPLICE, r};
use tree_sitter::Node;

/// The prefix that makes a function a React hook declaration.
const HOOK: &str = "hook";

// Function expressions and declarations.
impl B<'_, '_> {
    /// `anonymousFunction`: a function or arrow function expression.
    pub(super) fn anonymous_function(&self, n: Node) -> J {
        if n.kind() == "arrow_function" {
            let arrow = self.arrow_function(n);
            return if self.ts() {
                r(self.src, "anonymousFunction", vec![arrow])
            } else {
                r(self.src, "anonymousFunction", arrow_children(arrow))
            };
        }
        if field(n, "name").is_some() {
            return r(self.src,
                "anonymousFunction",
                vec![self.function_declaration(n, false)],
            );
        }
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "async" | "function" | "*" => children.push(self.lit(c)),
                "type_parameters" => children.push(self.type_parameters(c)),
                "formal_parameters" => children.extend(self.formal_parameters(c)),
                "type_annotation" | "asserts_annotation" | "type_predicate_annotation" => {
                    children.push(self.type_annotation(c))
                }
                "statement_block" => children.extend(self.body_children(c)),
                _ => {}
            }
        }
        r(self.src, "anonymousFunction", children)
    }

    /// An arrow function whose type parameters a `variableDeclaration` took.
    pub(super) fn anonymous_function_without_type_parameters(&self, n: Node) -> J {
        r(self.src, "anonymousFunction", vec![self.arrow(n, false)])
    }

    /// `arrowFunctionDeclaration` (TypeScript) or the children of `ArrowFunction` (JavaScript).
    pub(super) fn arrow_function(&self, n: Node) -> J {
        self.arrow(n, true)
    }

    fn arrow(&self, n: Node, with_type_parameters: bool) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "async" | "=>" => children.push(self.lit(c)),
                "type_parameters" if with_type_parameters => children.push(self.type_parameters(c)),
                "formal_parameters" => {
                    children.push(r(self.src, "arrowFunctionParameters", self.formal_parameters(c)));
                }
                "type_annotation" | "asserts_annotation" | "type_predicate_annotation" => {
                    children.push(self.type_annotation(c))
                }
                _ if field(n, "parameter") == Some(c) => {
                    children.push(r(self.src, "arrowFunctionParameters", vec![self.property_name(c)]));
                }
                _ if field(n, "body") == Some(c) => {
                    let body = if c.kind() == "statement_block" {
                        if self.ts() {
                            self.function_body(c)
                        } else {
                            vec![self.js_function_body(c)]
                        }
                    } else {
                        vec![self.expr(c)]
                    };
                    children.push(r(self.src, "arrowFunctionBody", body));
                }
                _ => {}
            }
        }
        r(self.src, "arrowFunctionDeclaration", children)
    }

    /// `'{' functionBody '}'` of TypeScript, whose `functionBody` has no braces.
    pub(super) fn function_body(&self, n: Node) -> Vec<J> {
        let parts = ch(n);
        let mut children = vec![self.lit(parts[0])];
        let inner: Vec<Node> = parts[1..parts.len().saturating_sub(1)].to_vec();
        let close = parts[parts.len() - 1];
        if inner.is_empty() {
            children.push(self.empty("functionBody", close.start_byte()));
        } else {
            children.push(r(self.src, "functionBody", vec![self.source_elements(&inner)]));
        }
        children.push(self.lit(close));
        children
    }

    /// `functionBody` of JavaScript: `'{' sourceElements? '}'`.
    pub(super) fn js_function_body(&self, n: Node) -> J {
        let parts = ch(n);
        let mut children = vec![self.lit(parts[0])];
        let inner: Vec<Node> = parts[1..parts.len().saturating_sub(1)].to_vec();
        if !inner.is_empty() {
            children.push(self.source_elements(&inner));
        }
        children.push(self.lit(parts[parts.len() - 1]));
        r(self.src, "functionBody", children)
    }

    /// The body of a function of either dialect, as the children the declaring rule holds.
    pub(super) fn body_children(&self, n: Node) -> Vec<J> {
        if self.ts() {
            self.function_body(n)
        } else {
            vec![self.js_function_body(n)]
        }
    }

    /// `functionDeclaration`. `declare` is the `declare` token of an ambient declaration.
    pub(super) fn function_declaration(&self, n: Node, declare: bool) -> J {
        let _ = declare;
        if !self.ts() {
            return self.js_function_declaration(n);
        }
        let mut children = Vec::new();
        let mut sig: Vec<J> = Vec::new();
        let mut body = None;
        for c in ch(n) {
            match c.kind() {
                "async" | "function" | "*" | "declare" => children.push(self.lit(c)),
                "type_parameters" => sig.push(self.type_parameters(c)),
                "formal_parameters" => sig.extend(self.call_parameters(c)),
                "type_annotation" | "asserts_annotation" | "type_predicate_annotation" => {
                    sig.push(self.type_annotation(c));
                }
                "statement_block" => body = Some(c),
                ";" => {}
                _ if field(n, "name") == Some(c) => children.push(self.identifier(c)),
                _ => {}
            }
        }
        children.push(r(self.src, "callSignature", sig));
        match body {
            Some(b) => children.extend(self.function_body(b)),
            None => children.push(self.eos(n)),
        }
        r(self.src, "functionDeclaration", children)
    }

    fn js_function_declaration(&self, n: Node) -> J {
        let mut children = Vec::new();
        let mut hook = None;
        for c in ch(n) {
            match c.kind() {
                "function" if self.src.text(c).starts_with(HOOK) => {
                    hook = Some(c.start_byte());
                    children.push(self.tk("Identifier", c.start_byte(), c.start_byte() + HOOK.len()));
                }
                "async" | "function" | "*" => children.push(self.lit(c)),
                "formal_parameters" => children.extend(self.formal_parameters(c)),
                "statement_block" => children.push(self.js_function_body(c)),
                _ if field(n, "name") == Some(c) => children.push(match hook {
                    Some(at) => self.hook_name(at + HOOK.len(), c.end_byte()),
                    None => self.identifier(c),
                }),
                _ => {}
            }
        }
        r(self.src, "functionDeclaration", children)
    }

    /// The name of a Flow hook declaration, which tree-sitter read in part after the `function` a
    /// repair wrote over `hook` (see `flow::hooks_as_functions`): the word that ends at `end`.
    fn hook_name(&self, after_hook: usize, end: usize) -> J {
        let gap = &self.src.text[after_hook..end];
        let start = after_hook + (gap.len() - gap.trim_start().len());
        r(self.src, "identifier", vec![self.tk("Identifier", start, end)])
    }
}

// Formal parameters.
impl B<'_, '_> {
    /// `'(' formalParameterList? ')'`.
    pub(super) fn formal_parameters(&self, n: Node) -> Vec<J> {
        let parts = ch(n);
        let mut children = vec![self.lit(parts[0])];
        let inner = &parts[1..parts.len().saturating_sub(1)];
        if !inner.is_empty() {
            children.push(self.formal_parameter_list(inner));
        }
        if parts.len() > 1 {
            children.push(self.lit(parts[parts.len() - 1]));
        }
        children
    }

    fn formal_parameter_list(&self, inner: &[Node]) -> J {
        let mut children = Vec::new();
        let only_rest = inner.len() == 1 && is_rest(inner[0]);
        for c in inner {
            if c.kind() == "," {
                children.push(self.lit(*c));
            } else if is_rest(*c) {
                children.push(self.last_formal(*c));
            } else {
                children.push(self.formal_arg(*c));
            }
        }
        let _ = only_rest;
        r(self.src, "formalParameterList", children)
    }

    /// `formalParameterArg`.
    fn formal_arg(&self, n: Node) -> J {
        let mut children = Vec::new();
        if !matches!(n.kind(), "required_parameter" | "optional_parameter") {
            // A plain JavaScript parameter: a name, a pattern or a default.
            return self.js_formal_arg(n);
        }
        for c in ch(n) {
            match c.kind() {
                "decorator" => children.push(self.decorator(c)),
                "accessibility_modifier" => {
                    children.push(r(self.src, "accessibilityModifier", vec![self.lit(ch(c)[0])]));
                }
                "readonly" | "?" | "=" => children.push(self.lit(c)),
                "override_modifier" => children.push(self.lit(c)),
                "type_annotation" => children.push(self.type_annotation(c)),
                _ if field(n, "pattern") == Some(c) => children.push(self.assignable(c)),
                _ if field(n, "value") == Some(c) => children.push(self.expr(c)),
                _ => {}
            }
        }
        r(self.src, "formalParameterArg", children)
    }

    fn js_formal_arg(&self, n: Node) -> J {
        if n.kind() == "assignment_pattern" {
            let mut children = Vec::new();
            for c in ch(n) {
                match c.kind() {
                    "=" => children.push(self.lit(c)),
                    _ if field(n, "left") == Some(c) => children.push(self.assignable(c)),
                    _ if field(n, "right") == Some(c) => children.push(self.expr(c)),
                    _ => {}
                }
            }
            return r(self.src, "formalParameterArg", children);
        }
        r(self.src, "formalParameterArg", vec![self.assignable(n)])
    }

    /// `lastFormalParameterArg`: `Ellipsis identifier typeAnnotation?` (TypeScript) or
    /// `Ellipsis singleExpression` (JavaScript).
    fn last_formal(&self, n: Node) -> J {
        let rest = if n.kind() == "rest_pattern" {
            n
        } else {
            field(n, "pattern").unwrap_or(n)
        };
        let parts = ch(rest);
        let mut children = vec![self.lit(parts[0])];
        if let Some(name) = parts.get(1) {
            if self.ts() {
                children.push(self.identifier(*name));
            } else {
                children.push(self.pattern_expr(*name));
            }
        }
        if let Some(t) = ch(n).into_iter().find(|c| c.kind() == "type_annotation") {
            children.push(self.type_annotation(t));
        }
        r(self.src, "lastFormalParameterArg", children)
    }

    /// `assignable`: a name, a keyword or a pattern.
    pub(super) fn assignable(&self, n: Node) -> J {
        let inner = match n.kind() {
            "array_pattern" | "array" => self.array_literal(n),
            "object_pattern" | "object" => self.object_literal(n),
            "this" => r(self.src, "keyword", vec![self.lit(n)]),
            _ => {
                let text = self.src.text(n);
                if self.in_identifier(text) {
                    self.identifier(n)
                } else {
                    r(self.src, "keyword", vec![self.t(n)])
                }
            }
        };
        r(self.src, "assignable", vec![inner])
    }

    /// The children of `callSignature` for a parameter list: `'(' parameterList? ')'`.
    pub(super) fn call_parameters(&self, n: Node) -> Vec<J> {
        let parts = ch(n);
        let mut children = vec![self.lit(parts[0])];
        let inner = &parts[1..parts.len().saturating_sub(1)];
        if !inner.is_empty() {
            children.push(self.parameter_list(inner));
        }
        if parts.len() > 1 {
            children.push(self.lit(parts[parts.len() - 1]));
        }
        children
    }

    /// `parameterList` of TypeScript signatures.
    pub(super) fn parameter_list(&self, inner: &[Node]) -> J {
        let mut children = Vec::new();
        for c in inner {
            if c.kind() == "," {
                children.push(self.lit(*c));
            } else if is_rest(*c) {
                children.push(self.rest_parameter(*c));
            } else {
                children.push(r(self.src, "parameter", vec![self.parameter(*c)]));
            }
        }
        r(self.src, "parameterList", children)
    }

    fn rest_parameter(&self, n: Node) -> J {
        let rest = field(n, "pattern").unwrap_or(n);
        let parts = ch(rest);
        let mut children = vec![self.lit(parts[0])];
        if let Some(name) = parts.get(1) {
            children.push(self.pattern_expr(*name));
        }
        if let Some(t) = ch(n).into_iter().find(|c| c.kind() == "type_annotation") {
            children.push(self.type_annotation(t));
        }
        r(self.src, "restParameter", children)
    }

    /// `requiredParameter` or `optionalParameter`.
    fn parameter(&self, n: Node) -> J {
        let optional = n.kind() == "optional_parameter" || field(n, "value").is_some();
        let mut children = Vec::new();
        let mut decorators = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "decorator" => decorators.push(self.decorator(c)),
                "accessibility_modifier" => {
                    children.push(r(self.src, "accessibilityModifier", vec![self.lit(ch(c)[0])]));
                }
                "?" => children.push(self.lit(c)),
                "=" => {}
                "type_annotation" => children.push(self.type_annotation(c)),
                _ if field(n, "pattern") == Some(c) => {
                    children.push(r(self.src,
                        "identifierOrPattern",
                        vec![self.identifier_or_pattern(c)],
                    ));
                }
                _ if field(n, "value") == Some(c) => {
                    let eq = ch(n).into_iter().find(|x| x.kind() == "=");
                    let mut init = Vec::new();
                    if let Some(eq) = eq {
                        init.push(self.lit(eq));
                    }
                    init.push(self.expr(c));
                    children.push(r(self.src, "initializer", init));
                }
                _ => {}
            }
        }
        if !decorators.is_empty() {
            children.insert(0, r(self.src, "decoratorList", decorators));
        }
        r(self.src,
            if optional {
                "optionalParameter"
            } else {
                "requiredParameter"
            },
            children,
        )
    }
}

// Property names and assignments.
impl B<'_, '_> {
    fn identifier_or_pattern(&self, n: Node) -> J {
        match n.kind() {
            "array_pattern" => r(self.src, "bindingPattern", vec![self.array_literal(n)]),
            "object_pattern" => r(self.src, "bindingPattern", vec![self.object_literal(n)]),
            _ => self.identifier_name(n),
        }
    }

    /// `propertyName`.
    pub(super) fn property_name(&self, n: Node) -> J {
        let inner = match n.kind() {
            "string" => vec![self.t(n)],
            "number" => vec![self.numeric(n)],
            "computed_property_name" => {
                let parts = ch(n);
                let mut v = vec![self.lit(parts[0])];
                if let Some(e) = parts.get(1).filter(|c| c.is_named()) {
                    v.push(self.expr(*e));
                }
                if let Some(close) = parts.last().filter(|c| c.kind() == "]") {
                    v.push(self.lit(*close));
                }
                v
            }
            _ => vec![self.identifier_name(n)],
        };
        r(self.src, "propertyName", inner)
    }

    /// `classElementName`: a property name or a private name.
    pub(super) fn class_element_name(&self, n: Node) -> J {
        if n.kind() == "private_property_identifier" {
            r(self.src, "classElementName", vec![self.private_identifier(n)])
        } else {
            r(self.src, "classElementName", vec![self.property_name(n)])
        }
    }

    /// `propertyAssignment` of an object literal.
    pub(super) fn property_assignment(&self, n: Node) -> J {
        match n.kind() {
            "pair" | "pair_pattern" => self.pair_assignment(n),
            "object_assignment_pattern" => self.object_assignment(n),
            "shorthand_property_identifier" | "shorthand_property_identifier_pattern" => {
                if self.ts() {
                    r(self.src, "propertyAssignment", vec![self.identifier_or_keyword(n)])
                } else {
                    r(self.src, "propertyAssignment", vec![self.atom(n)])
                }
            }
            "spread_element" | "rest_pattern" => {
                let parts = ch(n);
                let mut children = vec![self.lit(parts[0])];
                if let Some(e) = parts.get(1) {
                    children.push(self.pattern_expr(*e));
                }
                r(self.src, "propertyAssignment", children)
            }
            "method_definition" => self.object_method(n),
            _ => r(self.src, "propertyAssignment", vec![self.expr(n)]),
        }
    }

    fn pair_assignment(&self, n: Node) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                ":" => children.push(self.lit(c)),
                _ if field(n, "key") == Some(c) => children.push(self.property_name(c)),
                _ if field(n, "value") == Some(c) => children.push(self.pattern_expr(c)),
                _ => {}
            }
        }
        r(self.src, "propertyAssignment", children)
    }

    fn object_assignment(&self, n: Node) -> J {
        if !self.ts() {
            // JavaScript has no `name = value` member: it is a shorthand assignment.
            return r(self.src, "propertyAssignment", vec![self.pattern_expr_assign(n)]);
        }
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "=" => children.push(self.lit(c)),
                _ if field(n, "left") == Some(c) => children.push(self.property_name(c)),
                _ if field(n, "right") == Some(c) => children.push(self.expr(c)),
                _ => {}
            }
        }
        r(self.src, "propertyAssignment", children)
    }

    fn pattern_expr_assign(&self, n: Node) -> J {
        let mut items = std::collections::VecDeque::new();
        if let Some(l) = field(n, "left") {
            items.push_back(super::expressions::Item::Atom(self.atom(l)));
        }
        if let Some(eq) = ch(n).into_iter().find(|c| c.kind() == "=") {
            items.push_back(super::expressions::Item::Bin(
                super::expressions::Op::Assignment,
                vec![self.lit(eq)],
            ));
        }
        if let Some(rt) = field(n, "right") {
            self.flat(rt, &mut items);
        }
        self.climb_all(&mut items)
    }

    /// `identifierOrKeyWord`.
    pub(super) fn identifier_or_keyword(&self, n: Node) -> J {
        let text = self.src.text(n);
        if matches!(text, "type" | "require" | "module") && !self.in_identifier(text)
            || matches!(text, "require" | "module")
        {
            r(self.src, "identifierOrKeyWord", vec![self.t(n)])
        } else {
            r(self.src, "identifierOrKeyWord", vec![self.identifier(n)])
        }
    }

    /// A method, getter or setter of an object literal.
    fn object_method(&self, n: Node) -> J {
        let parts = ch(n);
        let accessor = parts
            .iter()
            .find(|c| matches!(c.kind(), "get" | "set"))
            .copied();
        if let Some(kind) = accessor {
            return r(self.src, "propertyAssignment", vec![self.accessor(n, kind)]);
        }
        if !self.ts() {
            let mut children = Vec::new();
            for c in parts {
                match c.kind() {
                    "async" | "*" => children.push(self.lit(c)),
                    "formal_parameters" => children.extend(self.formal_parameters(c)),
                    "statement_block" => children.push(self.js_function_body(c)),
                    _ if field(n, "name") == Some(c) => children.push(self.property_name(c)),
                    _ => {}
                }
            }
            return r(self.src, "propertyAssignment", children);
        }
        let mut children = Vec::new();
        for c in parts {
            match c.kind() {
                "async" | "*" => children.push(self.lit(c)),
                "type_parameters" => children.push(self.type_parameters(c)),
                "formal_parameters" => children.extend(self.formal_parameters(c)),
                "type_annotation" => children.push(self.type_annotation(c)),
                "statement_block" => children.extend(self.body_children(c)),
                _ if field(n, "name") == Some(c) => children.push(self.property_name(c)),
                _ => {}
            }
        }
        r(self.src, "propertyAssignment", vec![r(self.src, "generatorMethod", children)])
    }
}

// Accessors.
impl B<'_, '_> {
    /// `getAccessor` or `setAccessor`.
    pub(super) fn accessor(&self, n: Node, kind: Node) -> J {
        let get = kind.kind() == "get";
        let mut children = Vec::new();
        let name = field(n, "name");
        let mut head = vec![self.lit(kind)];
        if let Some(name) = name {
            head.push(self.class_element_name(name));
        }
        if self.ts() {
            children.push(r(self.src, if get { "getter" } else { "setter" }, head));
        } else {
            let mut js_head = vec![self.identifier(kind)];
            if let Some(name) = name {
                js_head.push(self.class_element_name(name));
            }
            children.push(r(self.src, if get { "getter" } else { "setter" }, js_head));
        }
        for c in ch(n) {
            match c.kind() {
                "formal_parameters" => {
                    if get || self.ts() {
                        children.extend(self.formal_parameters(c));
                    } else {
                        children.extend(self.setter_parameter(c));
                    }
                }
                "type_annotation" => children.push(self.type_annotation(c)),
                "statement_block" => children.extend(self.body_children(c)),
                _ => {}
            }
        }
        if self.ts() {
            r(self.src, if get { "getAccessor" } else { "setAccessor" }, children)
        } else {
            J::R(SPLICE, children)
        }
    }

    /// The parameter of a JavaScript object setter: `'(' formalParameterArg ')'`.
    fn setter_parameter(&self, n: Node) -> Vec<J> {
        let mut v = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "(" | ")" | "," => v.push(self.lit(c)),
                _ => v.push(self.formal_arg(c)),
            }
        }
        v
    }
}

fn is_rest(n: Node) -> bool {
    n.kind() == "rest_pattern" || field(n, "pattern").is_some_and(|p| p.kind() == "rest_pattern")
}

/// The children of a rebuilt arrow function, for JavaScript, whose `ArrowFunction` has no node of
/// its own.
fn arrow_children(arrow: J) -> Vec<J> {
    match arrow {
        J::R(_, children) => children,
        other => vec![other],
    }
}
