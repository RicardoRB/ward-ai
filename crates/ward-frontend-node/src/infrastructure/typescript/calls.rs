//! Calls: `import(x)` and its phases, `await (x)` and the type arguments the parse text hid.

use super::builder::{B, Dialect, ch, field};
use super::expressions::{Item, Op, single};
use super::node::{J, r};
use super::tagged_template::with_type_arguments;
use std::collections::VecDeque;
use tree_sitter::Node;

impl B<'_, '_> {
    pub(super) fn flat_call(&self, n: Node, out: &mut VecDeque<Item>) {
        let Some(function) = field(n, "function") else {
            return;
        };
        let arguments = field(n, "arguments");
        if function.kind() == "import" && self.dialect == Dialect::JavaScript {
            // `import(x)`: the ImportExpression of the JavaScript grammar.
            let mut children = vec![self.lit(function)];
            if let Some((dot, phase)) = arguments.and_then(|args| self.import_phase(function, args)) {
                children.extend([dot, phase]);
            }
            if let Some(args) = arguments {
                for c in ch(args) {
                    if c.kind() == "(" || c.kind() == ")" {
                        children.push(self.lit(c));
                    } else if c.is_named() {
                        children.push(self.expr(c));
                    }
                }
            }
            out.push_back(Item::Atom(single(self.src, children)));
            return;
        }
        if self.is_await_call(function, n, arguments) {
            return self.flat_await_call(function, arguments, out);
        }
        match arguments.and_then(|args| self.import_phase(function, args)) {
            Some((dot, phase)) => {
                let import = single(self.src, vec![self.identifier_name(function)]);
                out.push_back(Item::Atom(single(self.src, vec![import, dot, phase])));
            }
            None => self.flat(function, out),
        }
        if let Some(targs) = field(n, "type_arguments") {
            self.push_type_arguments(targs, out);
        }
        let Some(args) = arguments else {
            return;
        };
        if args.kind() == "template_string" {
            self.push_hidden_type_arguments(function, args, out);
            out.push_back(Item::Post(Op::TemplateString, vec![self.template(args)]));
            return;
        }
        let chain =
            field(n, "optional_chain").or_else(|| ch(n).into_iter().find(|c| c.kind() == "?."));
        let mut tokens = Vec::new();
        if let (Some(chain), Dialect::JavaScript) = (chain, self.dialect) {
            tokens.push(self.lit(chain));
            tokens.push(self.arguments(args, None));
        } else {
            tokens.push(self.arguments(args, chain));
        }
        out.push_back(Item::Post(Op::Arguments, tokens));
    }

    /// The `.` and the phase of `import.defer(` or `import.source(`, which the parse text hid.
    fn import_phase(&self, function: Node, arguments: Node) -> Option<(J, J)> {
        if function.kind() != "import" {
            return None;
        }
        let gap = &self.src.text[function.end_byte()..arguments.start_byte()];
        let at = self.leaves.partition_point(|&(s, _)| s < function.end_byte());
        let &(dot, _) = self.leaves.get(at).filter(|&&(s, e)| e <= arguments.start_byte() && self.src.text[s..e].starts_with('.'))?;
        let (word, phase) = ["defer", "source"].iter().find_map(|w| gap.find(w).map(|i| (i, w)))?;
        let start = function.end_byte() + word;
        let dot = self.tk("'.'", dot, dot + 1);
        Some((dot, self.identifier_name_at(start, start + phase.len())))
    }

    /// `await (x)`: tree-sitter reads the call of a function named `await`, the grammar reads
    /// the operand of an `await`.
    fn is_await_call(&self, function: Node, call: Node, arguments: Option<Node>) -> bool {
        function.kind() == "identifier"
            && self.src.text(function) == "await"
            && field(call, "type_arguments").is_none()
            && field(call, "optional_chain").is_none()
            && arguments.is_some_and(|a| a.kind() == "arguments")
    }

    /// The `await` and its parenthesized operand; the member and call suffixes that follow bind
    /// tighter than the `await`, as in `await (a ? b : c).first()`.
    fn flat_await_call(&self, function: Node, arguments: Option<Node>, out: &mut VecDeque<Item>) {
        out.push_back(Item::Prefix(Op::Await, vec![self.lit(function)]));
        let Some(args) = arguments else {
            return;
        };
        let mut children = Vec::new();
        let mut parts = Vec::new();
        for c in ch(args) {
            match c.kind() {
                "(" => children.push(self.lit(c)),
                ")" => {
                    children.push(r(self.src, "expressionSequence", std::mem::take(&mut parts)));
                    children.push(self.lit(c));
                }
                "," => parts.push(self.lit(c)),
                _ => parts.push(self.expr(c)),
            }
        }
        out.push_back(Item::Atom(single(self.src, children)));
    }

    /// The type arguments that the parse text hid between a tag and its template, as for a call.
    fn push_hidden_type_arguments(&self, function: Node, template: Node, out: &mut VecDeque<Item>) {
        let text = self.src.text;
        let gap = &text[function.end_byte()..template.start_byte()];
        let lead = gap.len() - gap.trim_start().len();
        let (head, tail) = (gap.trim_start(), gap.trim_end());
        if !head.starts_with('<') || !tail.ends_with('>') {
            return;
        }
        let lt = function.end_byte() + lead;
        let gt = function.end_byte() + tail.len() - 1;
        with_type_arguments(text, lt, gt, |node| self.push_type_arguments(node, out));
    }
}
