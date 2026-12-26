//! `import("m")` types, also when the parse text hid them behind a name.

use super::super::builder::{B, ch, field};
use super::super::node::{J, r};
use tree_sitter::Node;

/// The keyword of a dynamic `import(...)` call.
const IMPORT: &str = "import";

impl B<'_, '_> {
    /// `importType`: `Import '(' StringLiteral ')' ('.' identifierName)* typeGeneric?`.
    pub(super) fn import_type(&self, n: Node) -> J {
        let mut children = Vec::new();
        self.import_type_parts(n, &mut children);
        r(self.src, "importType", children)
    }

    pub(super) fn import_type_parts(&self, n: Node, out: &mut Vec<J>) {
        match n.kind() {
            _ if n.child_count() == 0 && self.masked_import(n) => self.masked_import_type(n, out),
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

    pub(super) fn import_member_parts(&self, n: Node, out: &mut Vec<J>) {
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

    pub(super) fn import_call_parts(&self, n: Node, out: &mut Vec<J>) {
        out.push(self.tk("'import'", n.start_byte(), n.start_byte() + IMPORT.len()));
        if let Some(args) = field(n, "arguments") {
            out.extend(ch(args).into_iter().map(|c| if c.is_named() { self.t(c) } else { self.lit(c) }));
        }
    }

    pub(super) fn import_nested_parts(&self, n: Node, out: &mut Vec<J>) {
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
    pub(super) fn masked_import(&self, n: Node) -> bool {
        let text = self.src.text(n);
        text.strip_prefix("import").is_some_and(|rest| rest.trim_start_matches(' ').starts_with('('))
    }

    /// The `'import' '(' StringLiteral ')'` of a name that hides `import("m")`, read from the source.
    pub(super) fn masked_import_type(&self, n: Node, out: &mut Vec<J>) {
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
}
