//! How the never-returning functions of a TypeScript or JavaScript file are kept in the analysis
//! cache: the key, and the text of an entry. The text is the digest of its body on a line of its
//! own, then the body: each name on a line. Anything that does not decode exactly is no entry.

use crate::domain::flow::project::FactEntries;
use std::collections::BTreeSet;
use std::fmt::Write;
use ward_analysis_api::application::sha256;

/// The kind of entry, which keeps its keys apart from those of other entries.
const KIND: &str = "node-project-facts";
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
    // Each part is written after its length, which keeps the parts apart.
    fn key(&self, path: &str, text: &str) -> String {
        let mut framed = String::new();
        for part in [KIND, FORMAT, self.release.as_str(), path, &sha256(text)] {
            let _ = write!(framed, "{};{part}", part.len());
        }
        sha256(&framed)
    }

    fn encode(&self, names: &BTreeSet<String>) -> String {
        let body: String = names.iter().flat_map(|name| [name.as_str(), "\n"]).collect();
        format!("{}\n{body}", sha256(&body))
    }

    fn decode(&self, text: &str) -> Option<BTreeSet<String>> {
        let (digest, body) = text.split_once('\n')?;
        if digest != sha256(body) {
            return None;
        }
        body.split_inclusive('\n')
            .map(|line| line.strip_suffix('\n').filter(|name| !name.is_empty()).map(str::to_owned))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{FactEntries, StoredFacts};
    use std::collections::BTreeSet;
    use ward_analysis_api::application::sha256;

    fn set(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    fn key(release: &str, path: &str, text: &str) -> String {
        StoredFacts::new(release).key(path, text)
    }

    fn encode(names: &BTreeSet<String>) -> String {
        StoredFacts::new("1").encode(names)
    }

    fn decode(text: &str) -> Option<BTreeSet<String>> {
        StoredFacts::new("1").decode(text)
    }

    fn entry_of(body: &str) -> String {
        format!("{}\n{body}", sha256(body))
    }

    #[test]
    fn names_and_no_names_are_read_back() {
        for names in [set(&["fail", "naïve", "$stop"]), set(&[])] {
            assert_eq!(decode(&encode(&names)), Some(names));
        }
    }

    #[test]
    fn a_truncated_or_altered_entry_is_no_entry() {
        for names in [set(&["fail", "naïve"]), set(&[])] {
            let text = encode(&names);
            for (at, character) in text.char_indices() {
                assert_eq!(decode(&text[..at]), None, "cut at {at}");
                let other = if character == 'z' { "y" } else { "z" };
                let altered = format!("{}{other}{}", &text[..at], &text[at + character.len_utf8()..]);
                assert_eq!(decode(&altered), None, "altered at {at}");
            }
            assert_eq!(decode(&format!("{text}more\n")), None, "longer");
        }
    }

    #[test]
    fn a_body_that_is_not_names_is_no_entry_even_under_its_own_digest() {
        assert_eq!(decode(&entry_of("a\nb\n")), Some(set(&["a", "b"])));
        for body in ["a", "a\nb", "\n", "a\n\n"] {
            assert_eq!(decode(&entry_of(body)), None, "{body:?}");
        }
    }

    #[test]
    fn the_key_holds_the_release_the_path_and_the_text_apart() {
        let keys = [key("1", "a.ts", "x"), key("2", "a.ts", "x"), key("1", "b.ts", "x"), key("1", "a.tsx", "x"), key("1", "a.ts", "y"), key("1a", ".ts", "x")];
        assert_eq!(keys.iter().collect::<BTreeSet<_>>().len(), keys.len());
    }
}
