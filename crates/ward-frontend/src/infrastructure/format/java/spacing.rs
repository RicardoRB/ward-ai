//! Whether two tokens on one line are separated by a space. The role of an operator (prefix,
//! postfix, cast, type-argument bracket) comes from the tokens around it and from the parse tree.

use super::atoms::Atom;
use super::facts::Facts;
use super::words;
use std::collections::HashSet;

const MULTI_TOKEN: [&str; 20] = [
    "<<", ">>", "<=", ">=", "==", "!=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "&&", "||",
    "++", "--", "->", "::",
];
const NONE_BEFORE: [&str; 8] = [")", "]", ",", ";", ".", "::", "...", "}"];
const NONE_AFTER: [&str; 5] = ["(", "[", ".", "::", "@"];

/// The operators and casts of one source, classified once.
pub(super) struct Spacing<'a> {
    facts: &'a Facts,
    prefix: HashSet<usize>,
    postfix: HashSet<usize>,
    cast_close: HashSet<usize>,
}

/// An atom with its index among all atoms.
type Code<'a> = (usize, &'a Atom);

impl<'a> Spacing<'a> {
    pub(super) fn new(atoms: &'a [Atom], facts: &'a Facts) -> Self {
        let mut spacing = Self {
            facts,
            prefix: HashSet::new(),
            postfix: HashSet::new(),
            cast_close: HashSet::new(),
        };
        let codes: Vec<Code> = atoms
            .iter()
            .enumerate()
            .filter(|(_, atom)| !atom.is_comment())
            .collect();
        for i in 0..codes.len() {
            if codes[i].1.text == "(" && !spacing.operand_end(&codes, i.checked_sub(1)) {
                spacing.classify_cast(&codes, i);
            }
        }
        for i in 0..codes.len() {
            spacing.classify_operator(&codes, i);
        }
        spacing
    }

    /// Whether a space separates two tokens on the same line.
    pub(super) fn space_between(&self, before: Code, after: Code) -> bool {
        let second = after.1.text.as_str();
        let joined = format!("{}{second}", before.1.text);
        if MULTI_TOKEN.contains(&joined.as_str()) && !after.1.gap_space {
            return false;
        }
        if self.is_none_before(after) || self.is_none_after(before) {
            return false;
        }
        if second == "(" || second == "[" {
            return self.space_before_opening(before, second);
        }
        !(second == "<" && self.is_angle(after.0) && words::is_identifier(before.1))
    }

    /// A call, declaration or index opens right after a name; a keyword or operator does not.
    fn space_before_opening(&self, before: Code, opening: &str) -> bool {
        let text = before.1.text.as_str();
        if opening == "[" {
            return !(words::is_identifier(before.1)
                || words::PRIMITIVES.contains(&text)
                || text == "]");
        }
        words::KEYWORD_PAREN.contains(&text)
            || !(words::is_identifier(before.1)
                || text == ")"
                || text == "]"
                || self.is_angle_close(before))
    }

    fn classify_cast(&mut self, codes: &[Code], open: usize) {
        let atoms: Vec<&Atom> = codes.iter().map(|code| code.1).collect();
        let Some(close) = words::matching_close(&atoms, open) else {
            return;
        };
        if close + 1 >= atoms.len()
            || close == open + 1
            || words::follows_keyword_paren(&atoms, open.checked_sub(1))
            || !words::cast_content_is_type(&atoms, open, close)
        {
            return;
        }
        let next = atoms[close + 1];
        let primitive_sign =
            words::PRIMITIVES.contains(&atoms[open + 1].text.as_str()) && words::is_sign(next);
        if words::starts_operand(next) || primitive_sign {
            self.cast_close.insert(codes[close].0);
        }
    }

    fn classify_operator(&mut self, codes: &[Code], index: usize) {
        let (id, atom) = codes[index];
        let text = atom.text.as_str();
        let after_operand = self.operand_end(codes, index.checked_sub(1));
        if text == "!" || text == "~" || (!after_operand && (text == "+" || text == "-")) {
            self.prefix.insert(id);
        } else if text == "++" || text == "--" {
            if after_operand {
                self.postfix.insert(id);
            } else {
                self.prefix.insert(id);
            }
        }
    }

    fn operand_end(&self, codes: &[Code], index: Option<usize>) -> bool {
        let Some(index) = index else { return false };
        let (id, atom) = codes[index];
        let text = atom.text.as_str();
        if text == ")" {
            return !self.cast_close.contains(&id);
        }
        text == "]"
            || self.postfix.contains(&id)
            || words::is_literal(text)
            || words::is_identifier(atom)
    }

    fn is_none_before(&self, code: Code) -> bool {
        let text = code.1.text.as_str();
        NONE_BEFORE.contains(&text)
            || self.postfix.contains(&code.0)
            || self.is_angle_close(code)
            || (text == ":" && self.facts.hard_after.contains(&code.0))
    }

    fn is_none_after(&self, code: Code) -> bool {
        let text = code.1.text.as_str();
        NONE_AFTER.contains(&text)
            || self.prefix.contains(&code.0)
            || self.cast_close.contains(&code.0)
            || (text == "<" && self.is_angle(code.0))
            || (text == "{" && self.facts.array_opens.contains(&code.0))
    }

    fn is_angle(&self, id: usize) -> bool {
        self.facts.angle_tokens.contains(&id)
    }

    fn is_angle_close(&self, code: Code) -> bool {
        code.1.text == ">" && self.is_angle(code.0)
    }
}
