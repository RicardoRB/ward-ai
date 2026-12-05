//! JSX elements, read with the token names of the JSX lexer modes.

use super::builder::{B, ch, field};
use super::node::{J, r};
use tree_sitter::Node;

impl B<'_, '_> {
    /// `jsxElement`.
    pub(super) fn jsx(&self, n: Node) -> J {
        match n.kind() {
            "jsx_self_closing_element" => r("jsxElement", vec![self.jsx_self_closing(n)]),
            "jsx_element" => {
                let open = field(n, "open_tag");
                let fragment = open.is_some_and(|o| field(o, "name").is_none());
                let mut children = Vec::new();
                let parts = ch(n);
                let mut pos = None;
                for c in &parts {
                    if Some(*c) == open {
                        if fragment {
                            let tokens = ch(*c);
                            children.push(self.tk(
                                "JsxOpenLt",
                                tokens[0].start_byte(),
                                tokens[0].end_byte(),
                            ));
                            if let Some(gt) = tokens.last() {
                                children.push(self.tk("JsxTagEnd", gt.start_byte(), gt.end_byte()));
                            }
                        } else {
                            children.push(self.jsx_opening(*c));
                        }
                        pos = Some(c.end_byte());
                        continue;
                    }
                    if c.kind() == "jsx_closing_element" {
                        self.jsx_text_gap(pos, c.start_byte(), &mut children);
                        if fragment {
                            let tokens = ch(*c);
                            children.push(self.tk(
                                "'</'",
                                tokens[0].start_byte(),
                                tokens[0].end_byte(),
                            ));
                            if let Some(gt) = tokens.last() {
                                children.push(self.tk(
                                    "JsxClosingTagEnd",
                                    gt.start_byte(),
                                    gt.end_byte(),
                                ));
                            }
                        } else {
                            children.push(self.jsx_closing(*c));
                        }
                        pos = None;
                        continue;
                    }
                    // A bare `&` that tree-sitter cannot read as an entity is text as well.
                    if c.kind() == "jsx_text"
                        || c.kind() == "html_character_reference"
                        || c.is_error()
                    {
                        continue;
                    }
                    self.jsx_text_gap(pos, c.start_byte(), &mut children);
                    children.push(self.jsx_child(*c));
                    pos = Some(c.end_byte());
                }
                if fragment {
                    r("jsxElement", vec![r("jsxFragment", children)])
                } else {
                    r("jsxElement", children)
                }
            }
            _ => r("jsxElement", vec![self.t(n)]),
        }
    }

    /// The text between two children: one `JsxText` token, as the lexer reads `~[{<]+`.
    fn jsx_text_gap(&self, from: Option<usize>, to: usize, out: &mut Vec<J>) {
        let Some(from) = from else {
            return;
        };
        if to > from {
            out.push(r("jsxText", vec![self.tk("JsxText", from, to)]));
        }
    }

    fn jsx_child(&self, n: Node) -> J {
        match n.kind() {
            "jsx_expression" => self.jsx_container(n),
            _ => self.jsx(n),
        }
    }

    /// `jsxExpressionContainer`: `OpenBrace singleExpression? CloseBrace`.
    fn jsx_container(&self, n: Node) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "{" | "}" => children.push(self.lit(c)),
                _ if c.is_named() => children.push(self.expr(c)),
                _ => {}
            }
        }
        r("jsxExpressionContainer", children)
    }

    fn jsx_opening(&self, n: Node) -> J {
        r("jsxOpeningElement", self.jsx_tag(n, "JsxTagEnd"))
    }

    fn jsx_self_closing(&self, n: Node) -> J {
        r("jsxSelfClosingElement", self.jsx_tag(n, "'/>'"))
    }

    fn jsx_tag(&self, n: Node, end: &str) -> Vec<J> {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "<" => children.push(self.tk("JsxOpenLt", c.start_byte(), c.end_byte())),
                ">" | "/>" => children.push(self.tk(end, c.start_byte(), c.end_byte())),
                "type_arguments" => children.push(self.type_arguments(c)),
                "jsx_attribute" => children.push(self.jsx_attribute(c)),
                "jsx_expression" => children.push(self.jsx_spread(c)),
                _ if field(n, "name") == Some(c) => children.push(self.jsx_name(c)),
                _ => {}
            }
        }
        children
    }

    fn jsx_closing(&self, n: Node) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "</" => children.push(self.tk("'</'", c.start_byte(), c.end_byte())),
                "<" => {
                    let slash = c.next_sibling().map_or(c.end_byte(), |s| s.end_byte());
                    children.push(self.tk("'</'", c.start_byte(), slash));
                }
                "/" => {}
                ">" => children.push(self.tk("JsxClosingTagEnd", c.start_byte(), c.end_byte())),
                _ if field(n, "name") == Some(c) => children.push(self.jsx_name(c)),
                _ => {}
            }
        }
        r("jsxClosingElement", children)
    }

    /// `jsxElementName`: `JsxIdentifier ((Dot | Colon) JsxIdentifier)*`.
    fn jsx_name(&self, n: Node) -> J {
        let mut tokens = Vec::new();
        self.jsx_name_tokens(n, &mut tokens);
        r("jsxElementName", tokens)
    }

    fn jsx_name_tokens(&self, n: Node, out: &mut Vec<J>) {
        match n.kind() {
            "member_expression" | "jsx_namespace_name" | "nested_identifier" => {
                for c in ch(n) {
                    if c.kind() == "." || c.kind() == ":" {
                        out.push(self.lit(c));
                    } else {
                        self.jsx_name_tokens(c, out);
                    }
                }
            }
            _ => out.push(self.tk("JsxIdentifier", n.start_byte(), n.end_byte())),
        }
    }

    fn jsx_attribute(&self, n: Node) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "=" => children.push(self.lit(c)),
                "jsx_namespace_name" => {
                    for p in ch(c) {
                        if p.kind() == ":" {
                            children.push(self.lit(p));
                        } else {
                            children.push(self.tk("JsxIdentifier", p.start_byte(), p.end_byte()));
                        }
                    }
                }
                "string" => children.push(r(
                    "jsxAttributeValue",
                    vec![self.tk("JsxStringLiteral", c.start_byte(), c.end_byte())],
                )),
                "jsx_expression" => {
                    children.push(r("jsxAttributeValue", vec![self.jsx_container(c)]));
                }
                "jsx_element" | "jsx_self_closing_element" => {
                    children.push(r("jsxAttributeValue", vec![self.jsx(c)]));
                }
                _ if c.is_named() => {
                    children.push(self.tk("JsxIdentifier", c.start_byte(), c.end_byte()));
                }
                _ => {}
            }
        }
        r("jsxAttribute", children)
    }

    /// `{...props}` as `jsxAttribute` over `jsxSpreadAttribute`.
    fn jsx_spread(&self, n: Node) -> J {
        let mut children = Vec::new();
        for c in ch(n) {
            match c.kind() {
                "{" | "}" => children.push(self.lit(c)),
                "spread_element" => {
                    let parts = ch(c);
                    children.push(self.lit(parts[0]));
                    if let Some(e) = parts.get(1) {
                        children.push(self.expr(*e));
                    }
                }
                _ if c.is_named() => children.push(self.expr(c)),
                _ => {}
            }
        }
        r("jsxAttribute", vec![r("jsxSpreadAttribute", children)])
    }
}
