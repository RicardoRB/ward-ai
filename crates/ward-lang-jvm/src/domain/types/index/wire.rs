//! The values of a stored file entry: numbers in decimal ending in `;`, flags, strings with their
//! length before them and the letter of a variant (see [`super::codec`] for the format).
use std::fmt::Write;

const END: char = ';';

/// The text read is not an entry.
#[derive(Debug)]
pub(super) struct NotAnEntry;

pub(super) type Decoded<T> = Result<T, NotAnEntry>;

pub(super) fn number_to(out: &mut String, value: u64) {
    // Writing to a String cannot fail.
    let _ = write!(out, "{value}{END}");
}

pub(super) fn text_to(out: &mut String, text: &str) {
    number_to(out, text.len() as u64);
    out.push_str(text);
}

/// Reads the values of a body from its start.
pub(super) struct Cursor<'a> {
    rest: &'a str,
}

impl<'a> Cursor<'a> {
    pub(super) fn new(body: &'a str) -> Self {
        Self { rest: body }
    }

    pub(super) fn at_end(&self) -> bool {
        self.rest.is_empty()
    }

    pub(super) fn wide(&mut self) -> Decoded<u64> {
        let (number, rest) = self.rest.split_once(END).ok_or(NotAnEntry)?;
        self.rest = rest;
        number.parse().map_err(|_| NotAnEntry)
    }

    pub(super) fn number(&mut self) -> Decoded<usize> {
        usize::try_from(self.wide()?).map_err(|_| NotAnEntry)
    }

    pub(super) fn text(&mut self) -> Decoded<&'a str> {
        let length = self.number()?;
        let (text, rest) = self.rest.split_at_checked(length).ok_or(NotAnEntry)?;
        self.rest = rest;
        Ok(text)
    }

    pub(super) fn letter(&mut self) -> Decoded<char> {
        let mut letters = self.rest.chars();
        let letter = letters.next().ok_or(NotAnEntry)?;
        self.rest = letters.as_str();
        Ok(letter)
    }

    pub(super) fn flag(&mut self) -> Decoded<bool> {
        match self.letter()? {
            'y' => Ok(true),
            'n' => Ok(false),
            _ => Err(NotAnEntry),
        }
    }
}
