//! The forms an entry body is made of: numbers written as decimal digits and `;`, strings as their
//! length in bytes and the bytes, lists as their count and their items. The reader takes only what
//! the writer writes, and never allocates for a count or a length that the text does not hold.

use std::fmt::{Display, Write};

/// How deep what holds itself, such as a type or a constant, may nest in a body, which bounds the
/// recursion of the writer and the reader. A level of nested type arguments takes some kilobytes of
/// stack in a debug build, so this stays far within the 2 MiB of a thread. A file that nests deeper
/// is parsed in every run.
pub(super) const MAX_DEPTH: usize = 64;

/// A body being written.
#[derive(Default)]
pub(super) struct Writer {
    body: String,
    depth: usize,
    /// Whether something was met that the reader refuses.
    unreadable: bool,
}

impl Writer {
    /// The body; none when the reader would refuse it.
    pub fn finish(self) -> Option<String> {
        (!self.unreadable).then_some(self.body)
    }

    /// Refuses the body unless `holds`.
    pub fn require(&mut self, holds: bool) {
        self.unreadable |= !holds;
    }

    pub fn number(&mut self, value: impl Display) {
        let _ = write!(self.body, "{value};");
    }

    pub fn flag(&mut self, value: bool) {
        self.number(u8::from(value));
    }

    pub fn string(&mut self, text: &str) {
        self.number(text.len());
        self.body.push_str(text);
    }

    /// The place of `value` in `all`.
    pub fn one_of<T: PartialEq>(&mut self, all: &[T], value: &T) {
        let at = all.iter().position(|known| known == value);
        self.require(at.is_some());
        self.number(at.unwrap_or_default());
    }

    pub fn list<I: IntoIterator>(&mut self, items: I, mut write: impl FnMut(&mut Self, I::Item)) {
        let items: Vec<I::Item> = items.into_iter().collect();
        self.number(items.len());
        items.into_iter().for_each(|item| write(self, item));
    }

    pub fn strings<'a>(&mut self, items: impl IntoIterator<Item = &'a String>) {
        self.list(items, |out, item| out.string(item));
    }

    pub fn option<T>(&mut self, value: Option<&T>, write: impl FnOnce(&mut Self, &T)) {
        self.flag(value.is_some());
        if let Some(value) = value {
            write(self, value);
        }
    }

    /// Writes what may hold itself, unless it is too deep to be read back.
    pub fn nested(&mut self, write: impl FnOnce(&mut Self)) {
        if self.depth >= MAX_DEPTH {
            self.unreadable = true;
            return;
        }
        self.depth += 1;
        write(self);
        self.depth -= 1;
    }
}

/// A value that does not decode.
#[derive(Debug)]
pub(super) struct Malformed;

/// What is left of a body.
pub(super) struct Reader<'a> {
    left: &'a str,
    depth: usize,
}

impl<'a> Reader<'a> {
    pub fn new(body: &'a str) -> Self {
        Self { left: body, depth: 0 }
    }

    pub fn is_done(&self) -> bool {
        self.left.is_empty()
    }

    /// A number, written as the writer writes it: no sign but `-`, no leading zero.
    pub fn integer<T: std::str::FromStr + Display>(&mut self) -> Option<T> {
        let (text, rest) = self.left.split_once(';')?;
        self.left = rest;
        text.parse::<T>().ok().filter(|value| value.to_string() == text)
    }

    pub fn number(&mut self) -> Option<usize> {
        self.integer()
    }

    pub fn flag(&mut self) -> Option<bool> {
        match self.number()? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }

    pub fn string(&mut self) -> Option<String> {
        let length = self.number()?;
        let text = self.left.get(..length)?.to_owned();
        self.left = &self.left[length..];
        Some(text)
    }

    pub fn one_of<T: Copy>(&mut self, all: &[T]) -> Option<T> {
        all.get(self.number()?).copied()
    }

    /// A count and as many items. The collection grows item by item, so a count beyond the text
    /// ends at its end and nothing is allocated for it.
    pub fn list<T, C: FromIterator<T>>(&mut self, read: impl Fn(&mut Self) -> Option<T>) -> Option<C> {
        let count = self.number()?;
        (0..count).map(|_| read(self)).collect()
    }

    /// A flag and, when it is set, a value.
    pub fn option<T>(&mut self, read: impl FnOnce(&mut Self) -> Option<T>) -> Result<Option<T>, Malformed> {
        match self.flag() {
            Some(true) => read(self).map(Some).ok_or(Malformed),
            Some(false) => Ok(None),
            None => Err(Malformed),
        }
    }

    /// Reads what may hold itself, down to the depth the writer writes.
    pub fn nested<T>(&mut self, read: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        if self.depth >= MAX_DEPTH {
            return None;
        }
        self.depth += 1;
        let found = read(self);
        self.depth -= 1;
        found
    }
}
