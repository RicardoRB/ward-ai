//! The bytes of a stored entry: numbers, counted strings, flags and places in a table (see the module above for the format).

const DATA_BITS: u32 = 6;
const DATA: u64 = 0x3f;
const MORE: u8 = 0x40;

/// The text read is not an entry.
#[derive(Debug)]
pub(in crate::application::rule) struct NotAnEntry;

pub(in crate::application::rule) type Decoded<T> = Result<T, NotAnEntry>;

pub(in crate::application::rule) fn number_to(out: &mut String, mut value: u64) {
    while value > DATA {
        out.push(char::from((value & DATA) as u8 | MORE));
        value >>= DATA_BITS;
    }
    out.push(char::from(value as u8));
}

/// The difference of `value` from `before`, with its sign in the lowest bit.
pub(in crate::application::rule) fn difference(value: usize, before: usize) -> u64 {
    let difference = value as i64 - before as i64;
    ((difference << 1) ^ (difference >> 63)) as u64
}

/// `before` moved by a difference that [`difference`] coded.
pub(in crate::application::rule) fn apply(coded: u64, before: usize) -> Decoded<usize> {
    let difference = (coded >> 1) as i64 ^ -((coded & 1) as i64);
    let before = i64::try_from(before).map_err(|_| NotAnEntry)?;
    usize::try_from(before.checked_add(difference).ok_or(NotAnEntry)?).map_err(|_| NotAnEntry)
}

/// Reads the values of a body from its start.
pub(in crate::application::rule) struct Cursor<'a> {
    body: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    pub(in crate::application::rule) fn new(body: &'a [u8]) -> Self {
        Self { body, at: 0 }
    }

    pub(in crate::application::rule) fn at_end(&self) -> bool {
        self.at == self.body.len()
    }

    fn wide(&mut self) -> Decoded<u64> {
        let (mut value, mut shift) = (0_u64, 0_u32);
        loop {
            let byte = *self.body.get(self.at).ok_or(NotAnEntry)?;
            self.at += 1;
            let bits = u64::from(byte) & DATA;
            if byte >= 0x80 || shift >= u64::BITS || (bits << shift) >> shift != bits {
                return Err(NotAnEntry);
            }
            value |= bits << shift;
            if byte & MORE == 0 {
                return Ok(value);
            }
            shift += DATA_BITS;
        }
    }

    pub(in crate::application::rule) fn number(&mut self) -> Decoded<usize> {
        usize::try_from(self.wide()?).map_err(|_| NotAnEntry)
    }

    /// `before` moved by the next difference.
    pub(in crate::application::rule) fn moved(&mut self, before: usize) -> Decoded<usize> {
        apply(self.wide()?, before)
    }

    /// A string with its length before it.
    pub(in crate::application::rule) fn text(&mut self) -> Decoded<&'a str> {
        let length = self.number()?;
        let end = self.at.checked_add(length).ok_or(NotAnEntry)?;
        let bytes = self.body.get(self.at..end).ok_or(NotAnEntry)?;
        let text = std::str::from_utf8(bytes).map_err(|_| NotAnEntry)?;
        self.at = end;
        Ok(text)
    }

    pub(in crate::application::rule) fn flag(&mut self) -> Decoded<bool> {
        match self.number()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(NotAnEntry),
        }
    }

    /// The item of `kinds` at the next place.
    pub(in crate::application::rule) fn one_of<T: Copy>(&mut self, kinds: &[T]) -> Decoded<T> {
        let place = self.number()?;
        kinds.get(place).copied().ok_or(NotAnEntry)
    }
}
