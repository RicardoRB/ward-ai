//! How the facts of a Python file are kept in the analysis cache: the key, and the text of an entry. The
//! text is the digest of its body on a line of its own, then the body: numbers written as decimal
//! digits and `;`, strings as their length in bytes and the bytes. Anything that does not decode
//! exactly is no entry.

use crate::domain::flow::project::{Declared, FactEntries, UnitFacts, Words};
use std::fmt::Write;
use ward_analysis_api::application::sha256;

/// The kind of entry, which keeps its keys apart from those of other entries.
const KIND: &str = "python-project-facts";
/// The number of the entry format, raised when the encoding or what an entry holds changes.
const FORMAT: &str = "1";

/// The entries of the facts of files, for one release of the engine.
#[derive(Debug, Clone)]
pub struct StoredFacts {
    release: String,
}

impl StoredFacts {
    /// The entries of the engine `release`, which is part of their keys.
    #[must_use]
    pub fn new(release: impl Into<String>) -> Self {
        Self { release: release.into() }
    }
}

impl FactEntries for StoredFacts {
    fn key(&self, path: &str, text: &str) -> String {
        key(&self.release, path, text)
    }

    fn encode(&self, facts: &UnitFacts) -> String {
        encode(facts)
    }

    fn decode(&self, text: &str) -> Option<UnitFacts> {
        decode(text)
    }
}

/// The key of the facts of the file at `path` that holds `text`, for the engine of `release`.
fn key(release: &str, path: &str, text: &str) -> String {
    let mut framed = String::new();
    for part in [KIND, FORMAT, release, path, &sha256(text)] {
        string(&mut framed, part);
    }
    sha256(&framed)
}

/// The text of the entry of `facts`.
fn encode(facts: &UnitFacts) -> String {
    let UnitFacts { words, declared } = facts;
    let Words { class_bases, imported, never_annotated } = words;
    let mut body = String::new();
    number(&mut body, usize::from(*never_annotated));
    strings(&mut body, class_bases.iter());
    strings(&mut body, imported.iter());
    number(&mut body, usize::from(declared.is_some()));
    if let Some(declared) = declared {
        write_declared(&mut body, declared);
    }
    format!("{}\n{body}", sha256(&body))
}

fn write_declared(body: &mut String, declared: &Declared) {
    let Declared { classes, never, imports } = declared;
    number(body, classes.len());
    for (name, bases) in classes {
        string(body, name);
        strings(body, bases.iter());
    }
    strings(body, never.iter());
    number(body, imports.len());
    for (name, target) in imports {
        string(body, name);
        string(body, target);
    }
}

fn number(body: &mut String, value: usize) {
    let _ = write!(body, "{value};");
}

fn string(body: &mut String, text: &str) {
    number(body, text.len());
    body.push_str(text);
}

fn strings<'a>(body: &mut String, items: impl ExactSizeIterator<Item = &'a String>) {
    number(body, items.len());
    items.for_each(|item| string(body, item));
}

/// The facts in `text`; none when `text` is not exactly one entry.
fn decode(text: &str) -> Option<UnitFacts> {
    let (digest, body) = text.split_once('\n')?;
    if digest != sha256(body) {
        return None;
    }
    let mut reader = Reader(body);
    let never_annotated = reader.flag()?;
    let class_bases = reader.list(Reader::string)?;
    let imported = reader.list(Reader::string)?;
    let declared = if reader.flag()? { Some(reader.declared()?) } else { None };
    let words = Words { class_bases, imported, never_annotated };
    reader.0.is_empty().then_some(UnitFacts { words, declared })
}

/// What is left of a body.
struct Reader<'a>(&'a str);

impl Reader<'_> {
    fn number(&mut self) -> Option<usize> {
        let (digits, rest) = self.0.split_once(';')?;
        if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        self.0 = rest;
        digits.parse().ok()
    }

    fn flag(&mut self) -> Option<bool> {
        match self.number()? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }

    fn string(&mut self) -> Option<String> {
        let length = self.number()?;
        let text = self.0.get(..length)?.to_owned();
        self.0 = &self.0[length..];
        Some(text)
    }

    /// A count and as many items. The collection grows item by item, so a count beyond the text
    /// ends at its end and nothing is allocated for it.
    fn list<T, C: FromIterator<T>>(&mut self, read: impl Fn(&mut Self) -> Option<T>) -> Option<C> {
        let count = self.number()?;
        (0..count).map(|_| read(self)).collect()
    }

    fn declared(&mut self) -> Option<Declared> {
        let classes = self.list(|reader| Some((reader.string()?, reader.list(Self::string)?)))?;
        let never = self.list(Self::string)?;
        let imports = self.list(|reader| Some((reader.string()?, reader.string()?)))?;
        Some(Declared { classes, never, imports })
    }
}

#[cfg(test)]
mod tests {
    use super::{Declared, UnitFacts, Words, decode, encode, key};
    use std::collections::{BTreeMap, BTreeSet};
    use ward_analysis_api::application::sha256;

    fn set(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    fn facts() -> UnitFacts {
        UnitFacts {
            words: Words { class_bases: set(&["Exception", "naïve"]), imported: set(&["a;1"]), never_annotated: true },
            declared: Some(Declared {
                classes: BTreeMap::from([("AppError".to_owned(), vec!["Exception".to_owned()])]),
                never: set(&["stop"]),
                imports: BTreeMap::from([("x".to_owned(), "pkg.x".to_owned())]),
            }),
        }
    }

    fn entry_of(body: &str) -> String {
        format!("{}\n{body}", sha256(body))
    }

    #[test]
    fn facts_with_and_without_declarations_are_read_back() {
        for facts in [facts(), UnitFacts { declared: None, ..facts() }, UnitFacts::default()] {
            assert_eq!(decode(&encode(&facts)), Some(facts));
        }
    }

    #[test]
    fn a_truncated_or_altered_entry_is_no_entry() {
        let text = encode(&facts());
        for (at, character) in text.char_indices() {
            assert_eq!(decode(&text[..at]), None, "cut at {at}");
            let other = if character == 'z' { "y" } else { "z" };
            let altered = format!("{}{other}{}", &text[..at], &text[at + character.len_utf8()..]);
            assert_eq!(decode(&altered), None, "altered at {at}");
        }
    }

    #[test]
    fn a_body_that_is_not_exactly_facts_is_no_entry_even_under_its_own_digest() {
        let text = encode(&UnitFacts::default());
        let body = text.split_once('\n').map_or("", |(_, body)| body);
        assert_eq!(decode(&entry_of(body)), Some(UnitFacts::default()));
        // Trailing bytes, a count and a length beyond the text, a flag that is neither 0 nor 1,
        // a number that is not digits, and a length inside a character.
        for body in ["0;0;0;0;x", "0;99999999999999999;", "0;1;999999999999;a", "2;0;0;0;", "+0;0;0;0;", ";0;0;0;", "0;1;1;é0;0;"] {
            assert_eq!(decode(&entry_of(body)), None, "{body}");
        }
    }

    #[test]
    fn the_key_holds_the_release_the_path_and_the_text_apart() {
        let keys = [key("1", "a.py", "x"), key("2", "a.py", "x"), key("1", "b.py", "x"), key("1", "a.py", "y"), key("1a", ".py", "x")];
        assert_eq!(keys.iter().collect::<BTreeSet<_>>().len(), keys.len());
    }
}
