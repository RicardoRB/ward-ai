//! The plugins that ship with Gradle: no version to pin.

/// One id per line.
const IDS: &str = include_str!("../../../resources/gradle-core-plugins.txt");

pub fn contains(id: &str) -> bool {
    !id.is_empty() && IDS.lines().any(|line| line == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_plugins_are_known_and_others_are_not() {
        assert!(contains("java") && contains("jacoco") && contains("wrapper"));
        assert!(!contains("org.springframework.boot") && !contains(""));
    }
}
