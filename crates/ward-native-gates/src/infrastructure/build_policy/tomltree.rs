//! Lookups in a TOML document that keeps the byte span of every value.

use toml::de::{DeTable, DeValue};
use toml::Spanned;

pub fn field<'a, 't>(table: &'a DeTable<'t>, key: &str) -> Option<&'a Spanned<DeValue<'t>>> {
    table.iter().find(|(name, _)| name.get_ref().as_ref() == key).map(|(_, value)| value)
}

/// The value at the dotted path (each step a table).
pub fn lookup<'a, 't>(table: &'a DeTable<'t>, path: &[&str]) -> Option<&'a Spanned<DeValue<'t>>> {
    let (first, rest) = path.split_first()?;
    let found = field(table, first)?;
    if rest.is_empty() {
        return Some(found);
    }
    lookup(found.get_ref().as_table()?, rest)
}

/// The keys of the table in document order.
pub fn keys<'a>(table: &'a DeTable<'_>) -> Vec<&'a str> {
    table.iter().map(|(name, _)| name.get_ref().as_ref()).collect()
}

/// The string at the path, when it is one.
pub fn string<'a>(table: &'a DeTable<'_>, path: &[&str]) -> Option<&'a str> {
    match lookup(table, path)?.get_ref() {
        DeValue::String(text) => Some(text.as_ref()),
        _ => None,
    }
}
