//! The text of the facts of a file, which the engine keeps in the cache: a format number, then
//! each field in turn. A string is its length in bytes, `:` and the string; a number ends with
//! `;`; a list is its size and its items. [`FileFacts::decode`] reads only a whole text of this
//! format.

use super::words::Words;
use super::{Callee, FileFacts, Flag, NameReference, NameUses, Passed};
use crate::domain::project::aliases::ExportAlias;
use crate::domain::project::dynamic_paths::Template;
use crate::domain::project::imports::ImportedName;
use crate::domain::project::jsdoc::Tags;
use crate::domain::project::members::MemberUsage;
use crate::domain::project::modules::{ModuleFacts, ModuleSpecifier, SPECIFIER_KINDS, Symbol};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::Span;

/// The number of this form of the text; a text of another one is no summary.
const FORMAT: usize = 3;

/// A value with a text form.
pub(in crate::domain::checks) trait Field: Sized {
    fn write(&self, out: &mut String);
    /// The value at the start of `input`, which moves past it; none when there is no such value.
    fn read(input: &mut &str) -> Option<Self>;
}

/// The text of `value` alone, with the format number.
pub(in crate::domain::checks) fn encode(value: &impl Field) -> String {
    let mut out = String::new();
    FORMAT.write(&mut out);
    value.write(&mut out);
    out
}

/// The value that the whole of `text` holds, when it is of this format.
pub(in crate::domain::checks) fn decode<T: Field>(mut text: &str) -> Option<T> {
    if usize::read(&mut text)? != FORMAT {
        return None;
    }
    let value = T::read(&mut text)?;
    text.is_empty().then_some(value)
}

fn number<'a>(input: &mut &'a str, end: char) -> Option<&'a str> {
    let (digits, rest) = input.split_once(end)?;
    *input = rest;
    Some(digits)
}

impl Field for usize {
    fn write(&self, out: &mut String) {
        out.push_str(&self.to_string());
        out.push(';');
    }

    fn read(input: &mut &str) -> Option<Self> {
        number(input, ';')?.parse().ok()
    }
}

impl Field for bool {
    fn write(&self, out: &mut String) {
        usize::from(*self).write(out);
    }

    fn read(input: &mut &str) -> Option<Self> {
        match usize::read(input)? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }
}

impl Field for String {
    fn write(&self, out: &mut String) {
        out.push_str(&self.len().to_string());
        out.push(':');
        out.push_str(self);
    }

    fn read(input: &mut &str) -> Option<Self> {
        let length: usize = number(input, ':')?.parse().ok()?;
        let (text, rest) = (input.get(..length)?, input.get(length..)?);
        *input = rest;
        Some(text.to_owned())
    }
}

impl Field for Span {
    fn write(&self, out: &mut String) {
        for part in [self.start_line(), self.start_column(), self.end_line(), self.end_column(), self.start_offset(), self.end_offset()] {
            part.write(out);
        }
    }

    fn read(input: &mut &str) -> Option<Self> {
        let mut part = || usize::read(input);
        let (start_line, start_column, end_line, end_column, start, end) = (part()?, part()?, part()?, part()?, part()?, part()?);
        Self::new(start_line, start_column, end_line, end_column, start, end).ok()
    }
}

impl<T: Field> Field for Option<T> {
    fn write(&self, out: &mut String) {
        self.is_some().write(out);
        if let Some(value) = self {
            value.write(out);
        }
    }

    fn read(input: &mut &str) -> Option<Self> {
        Some(if bool::read(input)? { Some(T::read(input)?) } else { None })
    }
}

/// Writes the size of a collection and its items.
fn write_all<'a, T: Field + 'a>(items: impl ExactSizeIterator<Item = &'a T>, out: &mut String) {
    items.len().write(out);
    for item in items {
        item.write(out);
    }
}

/// Reads a size and as many items.
fn read_all<T: Field, C: FromIterator<T>>(input: &mut &str) -> Option<C> {
    let size = usize::read(input)?;
    (0..size).map(|_| T::read(input)).collect()
}

impl<T: Field> Field for Vec<T> {
    fn write(&self, out: &mut String) {
        write_all(self.iter(), out);
    }

    fn read(input: &mut &str) -> Option<Self> {
        read_all(input)
    }
}

impl<T: Field + Ord> Field for BTreeSet<T> {
    fn write(&self, out: &mut String) {
        write_all(self.iter(), out);
    }

    fn read(input: &mut &str) -> Option<Self> {
        read_all(input)
    }
}

impl<K: Field + Ord, V: Field> Field for BTreeMap<K, V> {
    fn write(&self, out: &mut String) {
        self.len().write(out);
        for (key, value) in self {
            key.write(out);
            value.write(out);
        }
    }

    fn read(input: &mut &str) -> Option<Self> {
        let size = usize::read(input)?;
        (0..size).map(|_| Some((K::read(input)?, V::read(input)?))).collect()
    }
}

impl<A: Field, B: Field> Field for (A, B) {
    fn write(&self, out: &mut String) {
        self.0.write(out);
        self.1.write(out);
    }

    fn read(input: &mut &str) -> Option<Self> {
        Some((A::read(input)?, B::read(input)?))
    }
}

impl<A: Field, B: Field, C: Field> Field for (A, B, C) {
    fn write(&self, out: &mut String) {
        self.0.write(out);
        self.1.write(out);
        self.2.write(out);
    }

    fn read(input: &mut &str) -> Option<Self> {
        Some((A::read(input)?, B::read(input)?, C::read(input)?))
    }
}

/// The text form of a struct: its fields in the order written here.
macro_rules! fields {
    ($name:ident { $($field:ident),+ }) => {
        impl Field for $name {
            fn write(&self, out: &mut String) {
                $(self.$field.write(out);)+
            }

            fn read(input: &mut &str) -> Option<Self> {
                Some(Self { $($field: Field::read(input)?),+ })
            }
        }
    };
}

fields!(Symbol { name, span });
fields!(ImportedName { member, local, specifier, span });
fields!(ExportAlias { local, exported, span });
fields!(Tags { names, access });
fields!(MemberUsage { members, escaped });
fields!(Template { prefix, suffix });
fields!(Words { texts, digests });
fields!(NameUses { others, references });
fields!(NameReference { span, member });
fields!(Flag { name, span, index, exports, method, here });
fields!(Passed { named, stars, namespaces });
fields!(Callee { receiver, class, method });

impl Field for ModuleSpecifier {
    fn write(&self, out: &mut String) {
        SPECIFIER_KINDS.iter().position(|kind| *kind == self.kind).unwrap_or(SPECIFIER_KINDS.len()).write(out);
        self.specifier.write(out);
        self.span.write(out);
    }

    fn read(input: &mut &str) -> Option<Self> {
        let kind = SPECIFIER_KINDS.get(usize::read(input)?)?;
        Some(Self { kind, specifier: Field::read(input)?, span: Field::read(input)? })
    }
}

impl Field for ModuleFacts {
    fn write(&self, out: &mut String) {
        self.specifiers.write(out);
        self.exports.write(out);
        self.kinds.write(out);
        self.common_js.write(out);
    }

    fn read(input: &mut &str) -> Option<Self> {
        Some(Self {
            specifiers: Vec::read(input)?,
            exports: Vec::read(input)?,
            kinds: Vec::read(input)?,
            declared: Vec::new(),
            common_js: Vec::read(input)?,
        })
    }
}

fields!(FileFacts {
    modules, imports, shadowed, identifiers, words, opaque, aliases, tags, env_reads, generated, started, templates, usage,
    members, uses, flags, passed, calls, loads, public
});

impl FileFacts {
    /// The text [`Self::decode`] reads.
    #[must_use]
    pub fn encode(&self) -> String {
        encode(self)
    }

    /// The facts that `text` holds, or none when it is not what [`Self::encode`] writes.
    #[must_use]
    pub fn decode(text: &str) -> Option<Self> {
        decode(text)
    }
}
