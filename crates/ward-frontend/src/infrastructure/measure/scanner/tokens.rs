//! The words and signs between the brackets: what they tell about the statement, and the places
//! at operators where it can be cut.

use super::{Cut, Previous, Rank, Scanner};
use crate::infrastructure::measure::syntax::{Layout, Literals};

/// The words after which a value, and so maybe a regular expression, stands.
const BEFORE_VALUE: [&str; 12] =
    ["return", "typeof", "case", "do", "else", "in", "of", "new", "delete", "void", "yield", "await"];

/// The words of a statement whose `(` is followed by a block.
const BODIED: [&str; 9] = ["function", "fn", "if", "while", "for", "foreach", "switch", "catch", "match"];

/// The words of a statement whose commas are not between elements that can be read apart.
const DECLARING: [&str; 14] = [
    "class", "struct", "interface", "record", "implements", "extends", "throws", "permits", "where",
    "protocol", "extension", "object", "trait", "impl",
];

/// The signs of two characters that join two operands, and can be left out at a cut.
const PAIRS: [&str; 8] = ["&&", "||", "==", "!=", "<=", ">=", "??", "<<"];

pub(super) fn is_name(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$' || !byte.is_ascii()
}

impl Scanner<'_> {
    pub(super) fn word(&mut self) {
        let start = self.at;
        let length = self.text.as_bytes()[start..].iter().take_while(|&&byte| is_name(byte)).count();
        self.at += length;
        let text = self.text;
        let word = &text[start..self.at];
        self.previous =
            if BEFORE_VALUE.contains(&word) { Previous::Keyword } else { Previous::Operand };
        self.note_word(word);
    }

    fn note_word(&mut self, word: &str) {
        let end = self.at;
        let block_word = ["switch", "enum"]
            .into_iter()
            .chain(self.syntax.tails.iter().map(|(name, _)| *name))
            .find(|name| *name == word);
        // C#'s switch expression, `x switch {`, has arms and no labels.
        let arms = word == "switch"
            && self.syntax.literals == Literals::CSharp
            && !self.text[self.next_code(end)..].starts_with('(');
        let level = self.level();
        level.declares |= DECLARING.contains(&word);
        level.bodied |= BODIED.contains(&word);
        if block_word.is_some() && !arms {
            level.keyword = block_word;
        }
        if word == "return" && level.assigned.is_none() {
            level.assigned = Some(end);
        }
    }

    pub(super) fn sign(&mut self, byte: u8) -> Option<Cut> {
        let text = self.text;
        let rest = &text.as_bytes()[self.at..];
        let previous = self.previous;
        let width = PAIRS
            .iter()
            .chain(&[">>", "->", "=>", "++", "--", "+=", "-=", "*=", "/=", "..", "::", "?."])
            .find(|pair| rest.starts_with(pair.as_bytes()))
            .map_or(1, |pair| pair.len());
        let sign = &rest[..width];
        self.note_sign(sign);
        let at = self.at;
        self.at += width;
        self.previous = if matches!(sign, b"++" | b"--") && previous == Previous::Operand {
            Previous::Operand
        } else {
            Previous::Sign(sign[width - 1])
        };
        if previous != Previous::Operand {
            return None;
        }
        self.operator_cut(at, byte, width)
    }

    fn note_sign(&mut self, sign: &[u8]) {
        let end = self.at + sign.len();
        let arrow_body = sign == b"=>" && self.syntax.literals == Literals::CSharp;
        let level = self.level();
        match sign {
            b"<" => level.angles += 1,
            b">" => level.angles = level.angles.saturating_sub(1),
            b">>" => level.angles = level.angles.saturating_sub(2),
            b"=" if level.assigned.is_none() => level.assigned = Some(end),
            b":" if matches!(level.open, b'{' | b'[') && level.keyed.is_none() => {
                level.keyed = Some(end);
            }
            _ if arrow_body && level.assigned.is_none() => level.assigned = Some(end),
            _ => {}
        }
    }

    /// A cut at the sign of `width` bytes at `at`, which follows an operand.
    fn operator_cut(&self, at: usize, byte: u8, width: usize) -> Option<Cut> {
        // A condition outside brackets cannot be cut from its block.
        let level = &self.levels[self.levels.len() - 1];
        if level.statements && level.bodied {
            return None;
        }
        let bytes = self.text.as_bytes();
        let sign = &bytes[at..at + width];
        let next = bytes.get(at + width).copied().unwrap_or(0);
        if sign == b"." || sign == b"?." {
            let member = next.is_ascii_alphabetic() || next == b'_';
            return member.then_some(Cut { end: at, resume: at, rank: Rank::Member });
        }
        let single = width == 1 && b"+-*/%&|^".contains(&byte) && next != b'=' && next != byte;
        let pair = width == 2 && PAIRS.iter().any(|pair| sign == pair.as_bytes()) && next != b'=';
        let spaced = self.syntax.layout == Layout::Indented || next != b'>';
        ((single || pair) && spaced).then_some(Cut { end: at, resume: at + width, rank: Rank::Operator })
    }
}
