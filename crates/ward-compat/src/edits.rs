//! Edits a driver makes to a copied fixture before `ward init`: the package versions a row
//! declares, the Rust edition, the C# target framework and the Java release.

use serde_json::{Map, Value};

/// The `name@version` entries of a row's packages column, in order; the name may be scoped
/// (`@astrojs/check@0.9.12`).
pub fn parse_packages(spec: &str) -> Vec<(String, String)> {
    spec.split_whitespace()
        .filter_map(|entry| entry.rfind('@').filter(|at| *at > 0).map(|at| (entry[..at].to_owned(), entry[at + 1..].to_owned())))
        .collect()
}

/// `package.json` with each package set to its exact version in the `dependencies` or
/// `devDependencies` object that declares it, and added to `devDependencies` when neither does.
///
/// # Errors
/// When `content` is not a JSON object.
pub fn with_packages(content: &str, packages: &[(String, String)]) -> Result<String, String> {
    let mut document: Value = serde_json::from_str(content).map_err(|e| format!("package.json: {e}"))?;
    let root = document.as_object_mut().ok_or("package.json is not an object")?;
    for (name, version) in packages {
        if !set_declared(root, name, version) {
            let dev = root.entry("devDependencies").or_insert_with(|| Value::Object(Map::new()));
            dev.as_object_mut().ok_or("devDependencies is not an object")?.insert(name.clone(), Value::String(version.clone()));
        }
    }
    serde_json::to_string_pretty(&document).map(|text| text + "\n").map_err(|e| e.to_string())
}

fn set_declared(root: &mut Map<String, Value>, name: &str, version: &str) -> bool {
    let mut found = false;
    for section in ["dependencies", "devDependencies"] {
        if let Some(entry) = root.get_mut(section).and_then(Value::as_object_mut).and_then(|deps| deps.get_mut(name)) {
            *entry = Value::String(version.to_owned());
            found = true;
        }
    }
    found
}

/// `pyproject.toml` with each `name==version` requirement replacing the quoted requirement of the
/// same name, so a row can test one release of a framework.
///
/// # Errors
/// When the fixture does not declare a package.
pub fn pin_python_packages(pyproject: &str, packages: &str) -> Result<String, String> {
    let mut text = pyproject.to_owned();
    for requirement in packages.split_whitespace() {
        let name = requirement.split(['=', '<', '>', '~', '!']).next().unwrap_or(requirement);
        let (start, end) = quoted_requirement(&text, name).ok_or_else(|| format!("fixture does not declare {name}"))?;
        text.replace_range(start..end, &format!("\"{requirement}\""));
    }
    Ok(text)
}

/// The byte range of the first `"<name>..."` string, the name compared without case.
fn quoted_requirement(text: &str, name: &str) -> Option<(usize, usize)> {
    let needle = format!("\"{}", name.to_ascii_lowercase());
    let start = text.to_ascii_lowercase().find(&needle)?;
    let close = text[start + 1..].find('"')?;
    Some((start, start + 1 + close + 1))
}

/// The Cargo manifest with the `@EDITION@` placeholder set.
pub fn with_edition(manifest: &str, edition: &str) -> String {
    manifest.replace("@EDITION@", edition)
}

/// A C# project file whose `net8.0` target framework is the cell's.
pub fn with_target_framework(csproj: &str, framework: &str) -> String {
    csproj.replace("<TargetFramework>net8.0<", &format!("<TargetFramework>{framework}<"))
}

/// The `global.json` that pins an SDK major, since `dotnet` otherwise picks the newest SDK the
/// machine has, such as the one a CI image ships.
pub fn global_json(sdk: &str) -> String {
    format!("{{\"sdk\":{{\"version\":\"{sdk}.0.100\",\"rollForward\":\"latestFeature\"}}}}\n")
}

/// A file's text with `@RELEASE@` set to the JDK of the cell.
pub fn with_release(text: &str, jdk: u32) -> String {
    text.replace("@RELEASE@", &jdk.to_string())
}

/// A `pom.xml` with `snippet` added as the last dependencies.
pub fn with_maven_dependencies(pom: &str, snippet: &str) -> String {
    match pom.find("</dependencies>") {
        Some(close) => {
            let indent_start = pom[..close].trim_end().len();
            format!("{}{}{}", &pom[..indent_start], snippet, &pom[indent_start..])
        }
        None => pom.to_owned(),
    }
}

/// A Gradle build script with a dynamic dependency version, which `build-policy` rejects; the
/// Kotlin DSL and the Groovy DSL spell the call differently.
pub fn with_dynamic_gradle_dependency(script: &str, kotlin: bool) -> String {
    let dependency = if kotlin { "implementation(\"junit:junit:4.+\")" } else { "implementation 'junit:junit:4.+'" };
    format!("{script}\ndependencies {{\n    {dependency}\n}}\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packages_split_at_the_last_at_sign_so_a_scope_stays_in_the_name() {
        assert_eq!(
            parse_packages("vite@7.3.7 @astrojs/check@0.9.12"),
            [("vite".to_owned(), "7.3.7".to_owned()), ("@astrojs/check".to_owned(), "0.9.12".to_owned())]
        );
        assert!(parse_packages("").is_empty());
    }

    #[test]
    fn a_declared_package_is_set_where_it_is_and_a_missing_one_goes_to_dev_dependencies() {
        let package = r#"{"name":"x","scripts":{"vite":"vite build"},"dependencies":{"vue":"^3"},"devDependencies":{"vite":"^7.0.0"}}"#;
        let edited = with_packages(package, &parse_packages("vite@7.3.7 vitest@4.0.18")).expect("edited");
        let value: Value = serde_json::from_str(&edited).expect("json");
        assert_eq!(value["devDependencies"]["vite"], "7.3.7");
        assert_eq!(value["devDependencies"]["vitest"], "4.0.18");
        assert_eq!(value["dependencies"]["vue"], "^3");
        assert_eq!(value["scripts"]["vite"], "vite build");
    }

    #[test]
    fn a_manifest_without_dev_dependencies_gets_the_object() {
        let edited = with_packages(r#"{"name":"x"}"#, &parse_packages("svelte-check@4.7.6")).expect("edited");
        assert!(edited.contains("\"devDependencies\""), "{edited}");
    }

    #[test]
    fn a_python_pin_replaces_the_quoted_requirement_without_case() {
        let pyproject = "dependencies = [\n  \"Django>=5.2\",\n  \"httpx\",\n]\n";
        let pinned = pin_python_packages(pyproject, "django==6.1.2").expect("pinned");
        assert_eq!(pinned, "dependencies = [\n  \"django==6.1.2\",\n  \"httpx\",\n]\n");
        assert!(pin_python_packages(pyproject, "flask==3.0.3").is_err());
    }

    #[test]
    fn rust_csharp_and_java_placeholders_are_replaced() {
        assert_eq!(with_edition("edition = \"@EDITION@\"", "2024"), "edition = \"2024\"");
        assert_eq!(with_target_framework("<TargetFramework>net8.0</TargetFramework>", "net10.0"), "<TargetFramework>net10.0</TargetFramework>");
        assert_eq!(with_release("<release>@RELEASE@</release>", 17), "<release>17</release>");
        assert!(global_json("9").contains("\"9.0.100\""));
    }

    #[test]
    fn dependencies_are_added_before_the_closing_tag_and_its_indent() {
        let pom = "<dependencies>\n  <dependency/>\n</dependencies>\n";
        assert_eq!(with_maven_dependencies(pom, "\n  <added/>"), "<dependencies>\n  <dependency/>\n  <added/>\n</dependencies>\n");
        assert_eq!(with_maven_dependencies("<project/>", "x"), "<project/>");
    }

    #[test]
    fn a_dynamic_dependency_follows_the_gradle_dsl() {
        assert!(with_dynamic_gradle_dependency("plugins {}", true).contains("implementation(\"junit:junit:4.+\")"));
        assert!(with_dynamic_gradle_dependency("plugins {}", false).contains("implementation 'junit:junit:4.+'"));
    }
}
