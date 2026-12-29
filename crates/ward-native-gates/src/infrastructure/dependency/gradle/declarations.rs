//! The modules a Gradle build script declares, as `group:name`: string coordinates, map notation
//! and `libs.` aliases of the version catalog.

use ward_analysis_engine::domain::regex::StdBuiltin;
use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::LazyLock;
use toml::{Table, Value};

static COORDINATE: LazyLock<StdBuiltin> = LazyLock::new(|| StdBuiltin::new(r#"["']([A-Za-z0-9_.\-]+):([A-Za-z0-9_.\-]+)(?::[^"'\s]*)?["']"#));
static MAP_NOTATION: LazyLock<StdBuiltin> = LazyLock::new(|| StdBuiltin::new(r#"group\s*[:=]\s*["']([^"']+)["']\s*,\s*name\s*[:=]\s*["']([^"']+)["']"#));
static ALIAS: LazyLock<StdBuiltin> = LazyLock::new(|| StdBuiltin::new(r"\blibs\.([A-Za-z0-9_.]+)"));

pub struct GradleDeclarations {
    catalog: HashMap<String, String>,
}

impl GradleDeclarations {
    pub fn new(root: &Path) -> GradleDeclarations {
        GradleDeclarations { catalog: catalog(root) }
    }

    /// The `group:name` pairs `script` declares; an unreadable script declares none.
    pub fn declared(&self, script: &Path) -> BTreeSet<String> {
        let text = std::fs::read_to_string(script).unwrap_or_default();
        let mut names = BTreeSet::new();
        for pattern in [&COORDINATE, &MAP_NOTATION] {
            names.extend(pattern.captures_iter(&text).map(|found| format!("{}:{}", &found[1], &found[2])));
        }
        names.extend(ALIAS.captures_iter(&text).filter_map(|found| self.resolve_alias(&found[1])));
        names
    }

    /// `libs.a.b.c` names the entry `a.b.c`, or `a.b` when `c` is an accessor of it (`.get()`).
    fn resolve_alias(&self, alias: &str) -> Option<String> {
        let mut candidate = alias;
        loop {
            if let Some(found) = self.catalog.get(candidate) {
                return Some(found.clone());
            }
            candidate = &candidate[..candidate.rfind('.')?];
        }
    }
}

fn catalog(root: &Path) -> HashMap<String, String> {
    let Ok(text) = std::fs::read_to_string(root.join("gradle").join("libs.versions.toml")) else { return HashMap::new() };
    let Ok(parsed) = text.parse::<Table>() else { return HashMap::new() };
    let Some(Value::Table(libraries)) = parsed.get("libraries") else { return HashMap::new() };
    libraries.iter().filter_map(|(key, value)| module(value).map(|name| (key.replace(['-', '_'], "."), name))).collect()
}

fn module(value: &Value) -> Option<String> {
    if let Some(text) = value.as_str() {
        let mut parts = text.split(':');
        return Some(format!("{}:{}", parts.next()?, parts.next()?));
    }
    let table = value.as_table()?;
    if let Some(module) = table.get("module").and_then(Value::as_str) {
        return Some(module.to_owned());
    }
    Some(format!("{}:{}", table.get("group")?.as_str()?, table.get("name")?.as_str()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_patterns_compile() {
        assert!(COORDINATE.compiled() && MAP_NOTATION.compiled() && ALIAS.compiled());
    }
    use std::fs;

    #[test]
    fn coordinates_maps_and_catalog_aliases_are_declared() {
        let root = std::env::temp_dir().join(format!("ward-gradle-decl-{}", std::process::id()));
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
        fs::create_dir_all(root.join("gradle")).unwrap();
        let catalog = "[libraries]\nguava = \"com.google.guava:guava:33\"\nslf4j-api = { module = \"org.slf4j:slf4j-api\", version = \"2\" }\nmapped = { group = \"g\", name = \"n\" }\nbad = \"onlyone\"\nbroken = 3\n";
        fs::write(root.join("gradle/libs.versions.toml"), catalog).unwrap();
        let script = root.join("build.gradle.kts");
        fs::write(&script, "implementation(\"a.b:c:1.0\")\napi 'd:e'\ntestImplementation(libs.slf4j.api)\nimplementation(libs.guava.get())\nimplementation(libs.mapped)\nimplementation(libs.none)\nimplementation(group: 'x', name: 'y')\n").unwrap();
        let declarations = GradleDeclarations::new(&root);
        let found: Vec<String> = declarations.declared(&script).into_iter().collect();
        let missing = declarations.declared(&root.join("none.gradle"));
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
        assert_eq!(found, ["a.b:c", "com.google.guava:guava", "d:e", "g:n", "org.slf4j:slf4j-api", "x:y"]);
        assert!(missing.is_empty());
    }

    #[test]
    fn a_missing_or_broken_catalog_has_no_aliases() {
        let root = std::env::temp_dir().join(format!("ward-gradle-nocat-{}", std::process::id()));
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
        fs::create_dir_all(root.join("gradle")).unwrap();
        assert!(GradleDeclarations::new(&root).catalog.is_empty());
        fs::write(root.join("gradle/libs.versions.toml"), "[").unwrap();
        assert!(GradleDeclarations::new(&root).catalog.is_empty());
        fs::write(root.join("gradle/libs.versions.toml"), "[versions]\na = \"1\"\n").unwrap();
        assert!(GradleDeclarations::new(&root).catalog.is_empty());
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
    }
}
