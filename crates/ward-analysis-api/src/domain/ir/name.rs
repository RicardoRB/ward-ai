//! The short immutable text of a flow graph: a name, a qualifier, a type or an annotation.

use super::thin_list::ThinList;
use std::borrow::Borrow;
use std::collections::HashSet;
use std::fmt;
use std::ops::Deref;
use std::sync::Arc;

/// An immutable name of one pointer. A project holds millions of accesses and sites, and their
/// names repeat within a file, so an owned `String` for each costs 24 bytes and a copy of the text
/// (#1395); a clone of this shares the text, and [`FlowNames`] makes equal names one allocation. It
/// reads, compares, orders, hashes and prints as its text.
#[derive(Clone)]
pub struct FlowName(Arc<Box<str>>);

impl FlowName {
    /// The text of the name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Default for FlowName {
    fn default() -> Self {
        Self::from("")
    }
}

impl Deref for FlowName {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

impl AsRef<str> for FlowName {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl Borrow<str> for FlowName {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for FlowName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), formatter)
    }
}

impl fmt::Display for FlowName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.as_str(), formatter)
    }
}

impl PartialEq for FlowName {
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}

impl Eq for FlowName {}

impl PartialOrd for FlowName {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for FlowName {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.as_str().cmp(other.as_str())
    }
}

impl std::hash::Hash for FlowName {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.as_str().hash(state);
    }
}

impl From<&str> for FlowName {
    fn from(text: &str) -> Self {
        Self(Arc::new(text.into()))
    }
}

impl From<String> for FlowName {
    fn from(text: String) -> Self {
        Self(Arc::new(text.into_boxed_str()))
    }
}

impl From<&String> for FlowName {
    fn from(text: &String) -> Self {
        Self::from(text.as_str())
    }
}

impl From<&Self> for FlowName {
    fn from(name: &Self) -> Self {
        name.clone()
    }
}

impl From<FlowName> for String {
    fn from(name: FlowName) -> Self {
        name.as_str().to_owned()
    }
}

/// Lets a name and a text compare on either side.
macro_rules! equals_text {
    ($($text:ty),+) => {$(
        impl PartialEq<$text> for FlowName {
            fn eq(&self, other: &$text) -> bool {
                self.as_str() == AsRef::<str>::as_ref(other)
            }
        }

        impl PartialEq<FlowName> for $text {
            fn eq(&self, other: &FlowName) -> bool {
                AsRef::<str>::as_ref(self) == other.as_str()
            }
        }
    )+};
}

equals_text!(str, &str, String);

/// The annotations of a site that a frontend builds from text.
impl From<Vec<String>> for ThinList<FlowName> {
    fn from(texts: Vec<String>) -> Self {
        texts.into_iter().map(FlowName::from).collect()
    }
}

/// The names that one reader of a file has made, so that equal names of its graphs share one text.
#[derive(Default)]
pub struct FlowNames(HashSet<FlowName>);

impl FlowNames {
    /// The name of `text`, shared with every other name of that text made here.
    pub fn name(&mut self, text: &str) -> FlowName {
        if let Some(name) = self.0.get(text) {
            return name.clone();
        }
        let name = FlowName::from(text);
        self.0.insert(name.clone());
        name
    }

    /// The name equal to `name` that was seen first here.
    pub fn shared(&mut self, name: &FlowName) -> FlowName {
        if let Some(known) = self.0.get(name.as_str()) {
            return known.clone();
        }
        self.0.insert(name.clone());
        name.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::hash::{DefaultHasher, Hash, Hasher};

    fn hash(value: &impl Hash) -> u64 {
        let mut hasher = DefaultHasher::new();
        value.hash(&mut hasher);
        hasher.finish()
    }

    #[test]
    fn a_name_reads_compares_hashes_and_prints_as_its_text() {
        let name = FlowName::from("run");
        assert_eq!((hash(&name), hash(&Some(name.clone()))), (hash(&"run".to_owned()), hash(&Some("run".to_owned()))));
        assert_eq!(format!("{name:?} {name}"), "\"run\" run");
        assert!(name == "run" && "run" == name && name == "run".to_owned() && "run".to_owned() == name);
        assert!(FlowName::from("a") < FlowName::from("b"));
        assert_eq!(FlowName::default(), "");
        assert_eq!((std::mem::size_of::<FlowName>(), std::mem::size_of::<Option<FlowName>>()), (8, 8));
    }

    #[test]
    fn one_reader_holds_each_text_once() {
        let mut names = FlowNames::default();
        let first = names.name("total");
        assert_eq!(first.as_ptr(), names.name("total").as_ptr());
        assert_eq!(first.as_ptr(), names.shared(&FlowName::from("total")).as_ptr());
        assert_ne!(first.as_ptr(), names.name("price").as_ptr());
    }
}
