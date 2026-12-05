//! The plugins that ship with Gradle: no version to pin.

const IDS: [&str; 34] = [
    "java", "java-library", "java-platform", "java-gradle-plugin", "java-test-fixtures", "application", "groovy", "scala", "war", "ear", "jacoco",
    "maven-publish", "ivy-publish", "publishing", "signing", "codenarc", "distribution", "base", "idea", "eclipse", "version-catalog", "jvm-test-suite",
    "antlr", "visual-studio", "xcode", "cpp-application", "cpp-library", "swift-application", "swift-library", "build-dashboard", "project-report-plugin",
    "reporting-base", "lifecycle-base", "wrapper",
];

pub fn contains(id: &str) -> bool {
    IDS.contains(&id)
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
