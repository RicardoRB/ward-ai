//! The plugins Maven binds to a packaging when the POM does not name them, with the version the
//! super POM of Maven 3.9 gives them.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LifecyclePlugin {
    pub artifact: &'static str,
    pub version: &'static str,
}

const fn plugin(artifact: &'static str, version: &'static str) -> LifecyclePlugin {
    LifecyclePlugin { artifact, version }
}

const JAR: [LifecyclePlugin; 8] = [
    plugin("maven-clean-plugin", "3.2.0"),
    plugin("maven-resources-plugin", "3.4.0"),
    plugin("maven-compiler-plugin", "3.15.0"),
    plugin("maven-surefire-plugin", "3.5.4"),
    plugin("maven-jar-plugin", "3.5.0"),
    plugin("maven-install-plugin", "3.1.4"),
    plugin("maven-deploy-plugin", "3.1.4"),
    plugin("maven-site-plugin", "3.12.1"),
];

/// `jar` has all eight, `war` swaps the jar plugin for the war plugin, anything else (pom, …)
/// keeps clean, install, deploy and site.
pub fn for_packaging(packaging: &str) -> Vec<LifecyclePlugin> {
    match packaging {
        "jar" => JAR.to_vec(),
        "war" => JAR.iter().copied().filter(|entry| entry.artifact != "maven-jar-plugin").chain([plugin("maven-war-plugin", "3.4.0")]).collect(),
        _ => JAR.iter().copied().filter(|entry| ["clean", "install", "deploy", "site"].iter().any(|name| entry.artifact.starts_with(&format!("maven-{name}")))).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(packaging: &str) -> Vec<&'static str> {
        for_packaging(packaging).into_iter().map(|entry| entry.artifact).collect()
    }

    #[test]
    fn each_packaging_binds_its_own_plugins() {
        assert_eq!(names("jar").len(), 8);
        assert!(names("war").contains(&"maven-war-plugin") && !names("war").contains(&"maven-jar-plugin"));
        assert_eq!(names("pom"), ["maven-clean-plugin", "maven-install-plugin", "maven-deploy-plugin", "maven-site-plugin"]);
        assert_eq!(for_packaging("jar")[0].version, "3.2.0");
    }
}
