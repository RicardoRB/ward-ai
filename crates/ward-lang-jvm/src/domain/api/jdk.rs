//! The classes of the JDK: a list written once from the `jrt` image of JDK 25, or the listing of the
//! image of the JDK that runs the check.

use std::collections::HashSet;

const CLASS_SUFFIX: &str = ".class";
const MODULE_INFO: &str = "module-info";

/// The binary names of the classes of a JDK.
#[derive(Debug)]
pub struct JdkClasses {
    names: HashSet<String>,
}

impl JdkClasses {
    /// The bundled list: the public `java.*` and `javax.*` classes of JDK 25. It is the fallback when
    /// no JDK image can be read, so a class added after JDK 25 reads as unknown then.
    #[must_use]
    pub fn bundled() -> Self {
        Self {
            names: include_str!("jdk_classes.txt")
                .lines()
                .map(str::to_owned)
                .collect(),
        }
    }

    /// The classes of a `jimage list` listing: `Module:` headings and indented resource names.
    #[must_use]
    pub fn from_listing(listing: &str) -> Self {
        let names = listing
            .lines()
            .filter(|line| line.starts_with(char::is_whitespace))
            .filter_map(|line| line.trim().strip_suffix(CLASS_SUFFIX))
            .filter(|path| !path.ends_with(MODULE_INFO))
            .map(|path| path.replace('/', "."))
            .collect();
        Self { names }
    }

    /// Whether the JDK has a class of this binary name.
    #[must_use]
    pub fn exists(&self, binary_name: &str) -> bool {
        self.names.contains(binary_name)
    }

    /// How many classes it lists.
    #[must_use]
    pub fn len(&self) -> usize {
        self.names.len()
    }

    /// Whether it lists no class.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_listing_gives_the_binary_names_of_every_module_and_skips_the_rest() {
        let listing = "jimage: /x/lib/modules\n\nModule: java.base\n    META-INF/services/x\n    java/util/Map$Entry.class\n    module-info.class\n\nModule: jdk.internal.foo\n    jdk/internal/Foo.class\n";
        let classes = JdkClasses::from_listing(listing);
        assert!(classes.exists("java.util.Map$Entry") && classes.exists("jdk.internal.Foo"));
        assert!(!classes.exists("module-info") && !classes.exists("META-INF.services.x"));
        assert_eq!(classes.len(), 2);
    }

    #[test]
    fn the_bundled_list_knows_the_core_classes() {
        let classes = JdkClasses::bundled();
        assert!(classes.exists("java.lang.String") && !classes.is_empty());
    }
}
