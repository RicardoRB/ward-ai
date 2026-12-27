//! The bytes of a stored entry: numbers, counted strings, flags and places in a table (see the module above for the format).

const DATA_BITS: u32 = 6;
const DATA: u64 = 0x3f;
const MORE: u8 = 0x40;

/// The text read is not an entry.
#[derive(Debug)]
pub(super) struct NotAnEntry;

pub(super) type Decoded<T> = Result<T, NotAnEntry>;

pub(super) fn number_to(out: &mut String, mut value: u64) {
    while value > DATA {
        out.push(char::from((value & DATA) as u8 | MORE));
        value >>= DATA_BITS;
    }
    out.push(char::from(value as u8));
}

/// Reads the values of a body from its start.
pub(super) struct Cursor<'a> {
    body: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    pub(super) fn new(body: &'a [u8]) -> Self {
        Self { body, at: 0 }
    }

    pub(super) fn at_end(&self) -> bool {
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

    pub(super) fn number(&mut self) -> Decoded<usize> {
        usize::try_from(self.wide()?).map_err(|_| NotAnEntry)
    }

    /// `before` moved by the next difference.
    pub(super) fn moved(&mut self, before: usize) -> Decoded<usize> {
        let coded = self.wide()?;
        let difference = (coded >> 1) as i64 ^ -((coded & 1) as i64);
        let before = i64::try_from(before).map_err(|_| NotAnEntry)?;
        usize::try_from(before.checked_add(difference).ok_or(NotAnEntry)?).map_err(|_| NotAnEntry)
    }

    /// A string with its length before it.
    pub(super) fn text(&mut self) -> Decoded<&'a str> {
        let length = self.number()?;
        let end = self.at.checked_add(length).ok_or(NotAnEntry)?;
        let bytes = self.body.get(self.at..end).ok_or(NotAnEntry)?;
        let text = std::str::from_utf8(bytes).map_err(|_| NotAnEntry)?;
        self.at = end;
        Ok(text)
    }

    pub(super) fn flag(&mut self) -> Decoded<bool> {
        match self.number()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(NotAnEntry),
        }
    }

    /// The item of `kinds` at the next place.
    pub(super) fn one_of<T: Copy>(&mut self, kinds: &[T]) -> Decoded<T> {
        let place = self.number()?;
        kinds.get(place).copied().ok_or(NotAnEntry)
    }
}
