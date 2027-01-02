//! The signs that open and close a level or end a statement or element, and the cuts they give.

use super::{Cut, Previous, Rank, Scanner, tokens};
use crate::infrastructure::measure::level::{Block, Level};
use crate::infrastructure::measure::syntax::Layout;

impl Scanner<'_> {
    pub(super) fn code(&mut self, byte: u8) -> Option<Cut> {
        match byte {
            b'(' | b'[' | b'{' => {
                self.open(byte);
                None
            }
            b')' | b']' | b'}' => self.close(byte),
            b';' => self.semicolon(),
            b',' => self.comma(),
            _ if tokens::is_name(byte) => {
                self.word();
                None
            }
            _ => self.sign(byte),
        }
    }

    fn open(&mut self, byte: u8) {
        let at = self.at;
        let statements = byte == b'{';
        let mut level = Level { open: byte, at, start: at + 1, statements, ..Level::default() };
        if byte == b'{' {
            let parent = self.level();
            let keyword = parent.keyword.take();
            level.block = Block::after(keyword);
            level.tail = keyword.and_then(|word| self.tail_of(word)).unwrap_or("");
            self.level().bodied = false;
        }
        self.levels.push(level);
        self.at += 1;
        self.previous = Previous::Sign(byte);
    }

    fn tail_of(&self, word: &str) -> Option<&'static str> {
        self.syntax.tails.iter().find(|(name, _)| *name == word).map(|(_, tail)| *tail)
    }

    fn close(&mut self, byte: u8) -> Option<Cut> {
        let level = (self.levels.len() > 1).then(|| self.levels.pop()).flatten();
        let Some(level) = level.filter(|level| level.closing() == char::from(byte)) else {
            self.broken = true;
            return None;
        };
        let at = self.at;
        self.at += 1;
        self.previous = Previous::Operand;
        if byte != b'}' {
            // The parameters or the condition of the statement have been read.
            self.level().bodied = false;
            return None;
        }
        self.level().elide(level.at + 1, at);
        self.block_end(&level)
    }

    /// The `}` of a block may end a statement.
    fn block_end(&mut self, closed: &Level) -> Option<Cut> {
        let ends = self.syntax.layout != Layout::Indented
            && self.level().statements
            && self.a_statement_follows(closed);
        if !ends {
            return None;
        }
        let end = self.at;
        self.level().begin(end);
        Some(Cut { end, resume: end, rank: Rank::Statement })
    }

    fn semicolon(&mut self) -> Option<Cut> {
        let at = self.at;
        self.at += 1;
        self.previous = Previous::Sign(b';');
        if !self.level().statements {
            return None;
        }
        self.level().block.statement_ended();
        if self.continued_by_clause(None) {
            return None;
        }
        self.level().begin(at + 1);
        Some(Cut { end: at + 1, resume: at + 1, rank: Rank::Statement })
    }

    fn comma(&mut self) -> Option<Cut> {
        let at = self.at;
        self.at += 1;
        self.previous = Previous::Sign(b',');
        let level = self.level();
        let braces = level.open == b'{';
        let outside = level.open == 0 || (level.is_condition() && level.statements);
        if outside || (braces && (level.angles > 0 || level.declares)) {
            return None;
        }
        level.begin(at + 1);
        let rank = if braces { Rank::BraceElement } else { Rank::Element };
        Some(Cut { end: at, resume: at + 1, rank })
    }
}
