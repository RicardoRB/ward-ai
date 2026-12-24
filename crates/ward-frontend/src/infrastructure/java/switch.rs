//! Switch statements and expressions, and patterns.

use super::builder::{B, CONTEXTUAL, ch};
use super::node::{J, r};
use tree_sitter::Node;

/// The modifier that a misread record component keeps.
const FINAL: &str = "final";

/// True for the `ERROR` that tree-sitter-java 0.23.5 makes of `case A _, B _ ->` (Java 22): it
/// allows one pattern per label, so it wraps every pattern but the last, each with its comma, in
/// an `ERROR` that the last pattern follows.
pub(super) fn case_patterns_gap(error: Node) -> bool {
    let parts = ch(error);
    let alternates = parts.len().is_multiple_of(2)
        && parts
            .chunks(2)
            .all(|pair| pair[0].kind() == "pattern" && pair[1].kind() == ",");
    !parts.is_empty()
        && alternates
        && error.parent().is_some_and(|parent| parent.kind() == "switch_label")
        && error.next_sibling().is_some_and(|next| next.kind() == "pattern")
}

/// The patterns of a `case` label with the commas between them, or `None` for a label without a
/// pattern. `k` are the children of the `switch_label`.
fn case_patterns<'t>(k: &[Node<'t>]) -> Option<Vec<Node<'t>>> {
    match k.get(1) {
        Some(&x) if x.kind() == "pattern" => Some(vec![x]),
        Some(&x) if x.kind() == "ERROR" && case_patterns_gap(x) => {
            let mut parts = ch(x);
            parts.push(*k.get(2)?);
            Some(parts)
        }
        _ => None,
    }
}

fn word_at(bytes: &[u8], at: usize, word: &str) -> bool {
    let end = at + word.len();
    let boundary = |i: usize| !bytes.get(i).is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_' || *b == b'$');
    bytes.get(at..end) == Some(word.as_bytes()) && (at == 0 || boundary(at - 1)) && boundary(end)
}

/// `text` with each `final` that directly follows a `case` blanked to spaces, and the byte range of
/// each. tree-sitter-java 0.23.5 has no `final` in a `case` pattern (javac accepts it, JLS 14.30.1)
/// and recovers into a tree with no pattern, so the shape pass reads the cleared text and puts the
/// modifier back on the pattern it precedes.
pub(super) fn blank_case_finals(text: &str) -> (String, Vec<(usize, usize)>) {
    let bytes = text.as_bytes();
    let mut blanked = text.to_owned();
    let mut finals = Vec::new();
    for at in text.match_indices("case").map(|(at, _)| at).filter(|&at| word_at(bytes, at, "case")) {
        let after = at + "case".len();
        let start = after + bytes[after..].iter().take_while(|b| b.is_ascii_whitespace()).count();
        if start > after && word_at(bytes, start, "final") {
            let end = start + "final".len();
            blanked.replace_range(start..end, "     ");
            finals.push((start, end));
        }
    }
    (blanked, finals)
}

/// `text` with each `final` that stands after a `(` or `,` where the grammar went wrong in a record
/// pattern blanked, and the byte range of each. The grammar has no `final` on a record pattern
/// component (`Point(final int x)`, JLS 14.30.1): the recovery leaves an `ERROR`, an error in the
/// record pattern body, or reads the pattern as a lambda inside a `case` label.
pub(super) fn blank_component_finals(text: &str, root: Node) -> (String, Vec<(usize, usize)>) {
    let bytes = text.as_bytes();
    let mut blanked = text.to_owned();
    let mut finals = Vec::new();
    for at in text.match_indices(FINAL).map(|(at, _)| at).filter(|&at| word_at(bytes, at, FINAL)) {
        let before = bytes[..at].iter().rposition(|b| !b.is_ascii_whitespace());
        let after_open = before.is_some_and(|i| matches!(bytes[i], b'(' | b','));
        if after_open && root.descendant_for_byte_range(at, at + FINAL.len()).is_some_and(misread_component) {
            blanked.replace_range(at..at + FINAL.len(), &" ".repeat(FINAL.len()));
            finals.push((at, at + FINAL.len()));
        }
    }
    (blanked, finals)
}

/// Whether `node` sits in a place where the grammar misread a record pattern component.
fn misread_component(node: Node) -> bool {
    let mut up = std::iter::successors(Some(node), |n| n.parent());
    up.any(|n| {
        n.is_error()
            || (n.kind() == "record_pattern_body" && n.has_error())
            || (n.kind() == "lambda_expression"
                && std::iter::successors(n.parent(), |p| p.parent()).any(|p| p.kind() == "switch_label"))
    })
}

/// `typeType(classOrInterfaceType(classType(..)))` with `prefix` before the parts of the class type.
fn with_prefix(ty: J, prefix: [J; 2]) -> J {
    match ty {
        J::R("classType", parts) => J::R("classType", prefix.into_iter().chain(parts).collect()),
        J::R(kind, mut parts) => {
            if let Some(last) = parts.pop() {
                parts.push(with_prefix(last, prefix));
            }
            J::R(kind, parts)
        }
        other => other,
    }
}

impl B<'_, '_> {
    /// The `final` that stands before the pattern at byte `start`, if one was cleared there.
    fn case_final(&self, start: usize) -> Option<J> {
        let (from, to) = *self
            .case_finals
            .iter()
            .find(|(_, end)| self.src.text.get(*end..start).is_some_and(|gap| gap.trim().is_empty()))?;
        Some(r(self.src, "variableModifier", vec![self.tk("'final'", from, to)]))
    }

    /// The pattern of a `case` label, with the `final` that was cleared before it.
    fn case_pattern(&self, x: Node) -> J {
        let pattern = self.pattern(ch(x)[0]);
        let (J::R("pattern", mut parts), Some(modifier)) = (pattern.clone(), self.case_final(x.start_byte())) else {
            return pattern;
        };
        if parts.iter().any(|part| matches!(part, J::R("variableDeclarators", _))) {
            parts.insert(0, modifier);
        }
        J::R("pattern", parts)
    }

    pub(super) fn switch_as_expression(&self, s: Node) -> bool {
        let Some(body) = s.child_by_field_name("body") else {
            return false;
        };
        let groups: Vec<Node> = ch(body)
            .into_iter()
            .filter(|g| g.kind() != "{" && g.kind() != "}")
            .collect();
        if groups.iter().any(|g| g.kind() == "switch_rule") {
            return true;
        }
        if groups
            .last()
            .is_some_and(|g| ch(*g).last().is_some_and(|l| l.kind() == ":"))
        {
            return true;
        }
        groups.iter().any(|g| {
            ch(*g)
                .into_iter()
                .filter(|l| l.kind() == "switch_label")
                .any(|l| {
                    let lk = ch(l);
                    lk.iter().any(|x| x.kind() == "guard")
                        || lk.iter().filter(|x| x.kind() == ",").count() > 0
                        || case_patterns(&lk).is_some_and(|parts| parts.len() > 1)
                        || lk
                            .iter()
                            .any(|x| x.kind() == "pattern" && ch(*x)[0].kind() == "record_pattern")
                })
        })
    }

    pub(super) fn switch_head<'t>(&self, s: Node<'t>, c: &mut Vec<J>) -> Vec<Node<'t>> {
        let k = ch(s);
        c.push(self.t(k[0]));
        self.paren(k[1], c);
        let body = ch(k[2]);
        c.push(self.t(body[0]));
        body[1..body.len() - 1].to_vec()
    }

    pub(super) fn switch_statement(&self, s: Node, c: &mut Vec<J>) {
        let groups = self.switch_head(s, c);
        // tree-sitter makes a group of each label without statements; ANTLR's
        // `(switchLabel ':')+ blockStatement+` puts them in the group of the next statements.
        let mut gc = Vec::new();
        for g in groups {
            let mut stmts = Vec::new();
            for x in ch(g) {
                match x.kind() {
                    "switch_label" => gc.push(self.old_label(x)),
                    ":" => gc.push(self.t(x)),
                    _ => stmts.push(x),
                }
            }
            if !stmts.is_empty() {
                gc.extend(self.block_statements(&stmts));
                c.push(r(self.src, "switchBlockStatementGroup", std::mem::take(&mut gc)));
            }
        }
        let Some(body) = s.child_by_field_name("body") else {
            return;
        };
        c.extend(ch(body).last().map(|&last| self.t(last)));
    }

    pub(super) fn old_label(&self, l: Node) -> J {
        let k = ch(l);
        let mut c = vec![self.t(k[0])];
        if let Some(&x) = k.get(1) {
            if x.kind() == "pattern" {
                let tp = ch(ch(x)[0]);
                c.extend(self.case_final(x.start_byte()));
                c.push(self.type_type(tp[0]));
                c.push(self.ident(tp[1]));
            } else {
                c.push(self.ex(x));
            }
        }
        r(self.src, "switchLabel", c)
    }

    pub(super) fn switch_expression(&self, s: Node) -> Vec<J> {
        let mut c = Vec::new();
        let groups = self.switch_head(s, &mut c);
        for g in groups {
            let gk = ch(g);
            if g.kind() == "switch_rule" {
                let mut rc = self.new_label(gk[0]);
                rc.push(self.t(gk[1]));
                let out = gk[2];
                rc.push(if out.kind() == "block" {
                    r(self.src, "switchRuleOutcome", vec![self.block(out)])
                } else {
                    r(self.src,
                        "switchRuleOutcome",
                        vec![r(self.src, "blockStatement", vec![self.statement(out)])],
                    )
                });
                c.push(r(self.src, "switchLabeledRule", rc));
                continue;
            }
            // Colon labels: each label is a rule; the statements go to the last one.
            let labels: Vec<usize> = gk
                .iter()
                .enumerate()
                .filter(|(_, x)| x.kind() == "switch_label")
                .map(|(i, _)| i)
                .collect();
            let stmts_from = gk
                .iter()
                .rposition(|x| x.kind() == ":")
                .map_or(gk.len(), |i| i + 1);
            for (n, &li) in labels.iter().enumerate() {
                let mut rc = self.new_label(gk[li]);
                rc.push(self.t(gk[li + 1]));
                if n + 1 < labels.len() {
                    rc.push(J::empty(self.src, &self.leaves, "switchRuleOutcome", gk[li + 1].end_byte()));
                } else {
                    let stmts = &gk[stmts_from..];
                    rc.push(if stmts.is_empty() {
                        J::empty(self.src, &self.leaves, "switchRuleOutcome", gk[li + 1].end_byte())
                    } else if stmts.len() == 1 && stmts[0].kind() == "block" {
                        r(self.src, "switchRuleOutcome", vec![self.block(stmts[0])])
                    } else {
                        r(self.src, "switchRuleOutcome", self.block_statements(stmts))
                    });
                }
                c.push(r(self.src, "switchLabeledRule", rc));
            }
        }
        let Some(body) = s.child_by_field_name("body") else {
            return Vec::new();
        };
        c.extend(ch(body).last().map(|&last| self.t(last)));
        c
    }

    pub(super) fn new_label(&self, l: Node) -> Vec<J> {
        let k = ch(l);
        let mut c = vec![self.t(k[0])];
        if k.len() == 1 {
            return c;
        }
        if let Some(parts) = case_patterns(&k) {
            c.extend(parts.into_iter().map(|x| {
                if x.kind() == "," {
                    self.t(x)
                } else {
                    r(self.src, "casePattern", vec![self.case_pattern(x)])
                }
            }));
        } else if let Some(patterns) = self.patterns_read_as_calls(&k) {
            c.extend(patterns);
        } else {
            let list = k[1..]
                .iter()
                .take_while(|x| x.kind() != "guard")
                .map(|&x| {
                    if x.kind() == "," {
                        self.t(x)
                    } else {
                        self.ex(x)
                    }
                })
                .collect();
            c.push(r(self.src, "expressionList", list));
        }
        if let Some(&g) = k.iter().find(|x| x.kind() == "guard") {
            let gk = ch(g);
            c.push(r(self.src, "guard", vec![self.t(gk[0]), self.ex(gk[1])]));
        }
        c
    }

    // --- patterns --------------------------------------------------------------------------

    pub(super) fn pattern(&self, p: Node) -> J {
        match p.kind() {
            "record_pattern" => {
                let k = ch(p);
                let mut c = vec![self.record_type(k[0])];
                let body = ch(k[1]);
                c.push(self.t(body[0]));
                if body.len() > 2 {
                    let comps = body[1..body.len() - 1]
                        .iter()
                        .map(|&x| match x.kind() {
                            "," => self.t(x),
                            "record_pattern" => r(self.src, "componentPattern", vec![self.pattern(x)]),
                            _ => r(self.src, "componentPattern", vec![self.pattern(x)]),
                        })
                        .collect();
                    c.push(r(self.src, "componentPatternList", comps));
                }
                c.push(self.t(body[body.len() - 1]));
                r(self.src, "pattern", c)
            }
            "underscore_pattern" => r(self.src, "pattern", vec![self.raw(p)]),
            _ => {
                // type_pattern or record_pattern_component: a type and a name.
                let k = ch(p);
                if k.len() == 1 {
                    return r(self.src, "pattern", vec![self.raw(k[0])]);
                }
                let fin = (p.kind() == "record_pattern_component").then(|| self.case_final(p.start_byte())).flatten();
                self.type_pattern(fin, k[0], k[1])
            }
        }
    }

    pub(super) fn type_pattern(&self, fin: Option<J>, ty: Node, name: Node) -> J {
        let mut c: Vec<J> = fin.into_iter().collect();
        if ty.kind() == "annotated_type" {
            let parts = ch(ty);
            c.extend(parts[..parts.len() - 1].iter().map(|&a| self.varmod(a)));
            c.push(self.type_type(parts[parts.len() - 1]));
        } else if self.src.text(ty) == "var" {
            c.push(self.t(ty));
        } else {
            c.push(self.type_type(ty));
        }
        let id = r(self.src, "variableDeclaratorId", vec![self.ident(name)]);
        c.push(r(self.src,
            "variableDeclarators",
            vec![r(self.src, "variableDeclarator", vec![id])],
        ));
        r(self.src, "pattern", c)
    }
}

// Record patterns that the grammar does not read as such.
impl B<'_, '_> {
    /// The record patterns of a label that the grammar read as method calls, which it does for
    /// several patterns without a binding (`case A(), B(_)`). A call is never a case constant.
    fn patterns_read_as_calls(&self, k: &[Node]) -> Option<Vec<J>> {
        k[1..]
            .iter()
            .take_while(|x| x.kind() != "guard" && !matches!(x.kind(), "->" | ":"))
            .map(|&x| {
                if x.kind() == "," {
                    Some(self.t(x))
                } else {
                    Some(r(self.src, "casePattern", vec![self.pattern_read_as_call(x)?]))
                }
            })
            .collect()
    }

    fn pattern_read_as_call(&self, call: Node) -> Option<J> {
        if call.kind() != "method_invocation" || call.child_by_field_name("object").is_some() {
            return None;
        }
        let name = call.child_by_field_name("name")?;
        let arguments = ch(call.child_by_field_name("arguments")?);
        let (open, rest) = arguments.split_first()?;
        let (close, parts) = rest.split_last()?;
        let components = parts
            .iter()
            .map(|&part| self.component_read_as_argument(part))
            .collect::<Option<Vec<_>>>()?;
        let mut c = vec![self.record_type(name), self.t(*open)];
        if !components.is_empty() {
            c.push(r(self.src, "componentPatternList", components));
        }
        c.push(self.t(*close));
        Some(r(self.src, "pattern", c))
    }

    fn component_read_as_argument(&self, argument: Node) -> Option<J> {
        if argument.kind() == "," {
            return Some(self.t(argument));
        }
        let pattern = if self.src.text(argument) == "_" {
            r(self.src, "pattern", vec![self.raw(argument)])
        } else {
            self.pattern_read_as_call(argument)?
        };
        Some(r(self.src, "componentPattern", vec![pattern]))
    }

    /// The type of a record pattern, with the qualifier that was blanked before the parse put
    /// back as its package name, as the type of `a.B b` has it.
    fn record_type(&self, ty: Node) -> J {
        let name = self.type_type(ty);
        let Some(qualifier) = self.qualifiers.iter().find(|q| q.name == ty.start_byte()) else {
            return name;
        };
        let Some((&(from, to), package)) = qualifier.parts.split_last() else {
            return name;
        };
        qualifier.restored.set(true);
        let parts = package.iter().map(|&(s, e)| self.qualifier_part(s, e)).collect();
        let prefix = [r(self.src, "packageName", parts), self.tk("'.'", from, to)];
        with_prefix(name, prefix)
    }

    /// The token of an identifier or `.` of a blanked qualifier.
    fn qualifier_part(&self, start: usize, end: usize) -> J {
        let text = &self.src.text[start..end];
        if text == "." {
            self.tk("'.'", start, end)
        } else if CONTEXTUAL.contains(&text) {
            r(self.src, "identifier", vec![self.tk(&format!("'{text}'"), start, end)])
        } else {
            r(self.src, "identifier", vec![self.tk("IDENTIFIER", start, end)])
        }
    }
}
