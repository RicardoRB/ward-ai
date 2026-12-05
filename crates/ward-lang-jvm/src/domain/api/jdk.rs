//! The classes of the JDK, from a list written once from the `jrt` image of the JDK.

use std::collections::HashSet;

/// The binary names of the public `java.*` and `javax.*` classes of JDK 25.
///
/// Shortcut: the 0.12.x reader opens the `jimage` of the JDK that runs the check; this list is
/// fixed at JDK 25, so a class added later reads as unknown until the list is regenerated.
#[derive(Debug)]
pub struct JdkClasses {
    names: HashSet<&'static str>,
}

impl JdkClasses {
    /// The bundled list.
    #[must_use]
    pub fn bundled() -> Self {
        Self {
            names: include_str!("jdk_classes.txt").lines().collect(),
        }
    }

    /// Whether the JDK has a class of this binary name.
    #[must_use]
    pub fn exists(&self, binary_name: &str) -> bool {
        self.names.contains(binary_name)
    }
}
