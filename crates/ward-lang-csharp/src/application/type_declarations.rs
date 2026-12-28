//! How the entry of what a C# file declares is kept in the analysis cache: its key, and its text,
//! which is the digest of the body on a line of its own, then the body. An entry whose digest is
//! not that of its body is no entry.

use crate::domain::types::DeclarationEntries;
use std::fmt::Write;
use ward_analysis_api::application::sha256;

/// The kind of entry, which keeps its keys apart from those of other entries.
const KIND: &str = "csharp-declarations";
/// The number of the entry format, raised when the encoding or what an entry holds changes.
const FORMAT: &str = "1";

/// The entries of the declarations of files, for one release of the engine.
#[derive(Debug, Clone)]
pub struct StoredDeclarations {
    release: String,
}

impl StoredDeclarations {
    /// The entries of the engine `release`, which is part of their keys.
    #[must_use]
    pub fn new(release: impl Into<String>) -> Self {
        Self { release: release.into() }
    }
}

impl DeclarationEntries for StoredDeclarations {
    fn key(&self, path: &str, text: &str) -> String {
        let mut framed = String::new();
        for part in [KIND, FORMAT, &self.release, path, &sha256(text)] {
            let _ = write!(framed, "{};{part}", part.len());
        }
        sha256(&framed)
    }

    fn seal(&self, body: &str) -> String {
        format!("{}\n{body}", sha256(body))
    }

    fn open<'e>(&self, entry: &'e str) -> Option<&'e str> {
        let (digest, body) = entry.split_once('\n')?;
        (digest == sha256(body)).then_some(body)
    }
}

#[cfg(test)]
mod tests {
    use super::{DeclarationEntries, StoredDeclarations};
    use std::collections::BTreeSet;

    #[test]
    fn a_sealed_body_is_opened_again_and_a_cut_or_altered_entry_is_no_entry() {
        let entries = StoredDeclarations::new("1");
        let body = "3;naïve1;0;";
        let entry = entries.seal(body);
        assert_eq!(entries.open(&entry), Some(body));
        for (at, character) in entry.char_indices() {
            assert_eq!(entries.open(&entry[..at]), None, "cut at {at}");
            let other = if character == 'z' { "y" } else { "z" };
            let altered = format!("{}{other}{}", &entry[..at], &entry[at + character.len_utf8()..]);
            assert_eq!(entries.open(&altered), None, "altered at {at}");
        }
    }

    #[test]
    fn the_key_holds_the_release_the_path_and_the_text_apart() {
        let key = |release: &str, path: &str, text: &str| StoredDeclarations::new(release).key(path, text);
        let keys = [key("1", "a.cs", "x"), key("2", "a.cs", "x"), key("1", "b.cs", "x"), key("1", "a.cs", "y"), key("1a", ".cs", "x")];
        assert_eq!(keys.iter().collect::<BTreeSet<_>>().len(), keys.len());
        assert_eq!(keys[0], key("1", "a.cs", "x"));
    }
}
