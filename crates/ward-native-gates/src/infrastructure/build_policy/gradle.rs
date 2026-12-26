//! Reads the Gradle scripts (line by line, as text), the settings includes, the version catalog
//! and the wrapper version.

use super::tomltree::{field, keys, string};
use super::{paths, wrapper};
use crate::domain::build_policy::gradle_core;
use crate::domain::build_policy::{BuildEcosystem, BuildFileError, BuildModel, BuildModelReader, Declaration, DeclarationKind, Flag};
use regex::Regex;
use std::path::Path;
use toml::de::{DeTable, DeValue};
use toml::Spanned;

const SCRIPTS: [&str; 2] = ["build.gradle", "build.gradle.kts"];
const SETTINGS: [&str; 2] = ["settings.gradle", "settings.gradle.kts"];
const CATALOG_FILE: &str = "gradle/libs.versions.toml";
const WRAPPER: &str = "gradle/wrapper/gradle-wrapper.properties";
const QUOTED: &str = r#"["']([^"']*)["']"#;
const CONFIGURATIONS: [&str; 12] = [
    "implementation", "api", "compileOnly", "runtimeOnly", "testImplementation", "testCompileOnly", "testRuntimeOnly", "annotationProcessor", "kapt", "ksp", "developmentOnly", "classpath",
];
const COORDINATE_PARTS: usize = 3;
/// The capture group of the plugin version in the `plugin` pattern.
const PLUGIN_VERSION_GROUP: usize = 4;

pub struct GradleBuildReader;

fn declaration(kind: DeclarationKind, name: String, version: Option<String>, section: &str, file: &str, line: usize, flag: Flag) -> Declaration {
    Declaration { ecosystem: BuildEcosystem::Gradle, kind, name, version, section: section.to_owned(), identity: String::new(), file: file.to_owned(), line, flag }
}

fn plugin(text: &str, file: &str, line: usize, out: &mut Vec<Declaration>) {
    let Ok(pattern) = Regex::new(&format!(r"\b(id|kotlin)\s*\(?\s*{QUOTED}\s*\)?\s+version\s+(\(?\s*{QUOTED}|[^\s)]+)")) else { return };
    let Some(found) = pattern.captures(text) else { return };
    let id = if &found[1] == "kotlin" { format!("org.jetbrains.kotlin.{}", &found[2]) } else { found[2].to_owned() };
    if gradle_core::contains(&id) {
        return;
    }
    let version = found.get(PLUGIN_VERSION_GROUP).map(|inner| inner.as_str().to_owned());
    let flag = if version.is_none() { Flag::Undeterminable } else { Flag::None };
    out.push(declaration(DeclarationKind::Plugin, id, version, "plugins", file, line, flag));
}

fn dependency(text: &str, file: &str, line: usize, locked: bool, out: &mut Vec<Declaration>) {
    let Ok(pattern) = Regex::new(&format!(r"^\s*(\w+)\s*\(?\s*{QUOTED}\s*\)?\s*$")) else { return };
    let Some(found) = pattern.captures(text).filter(|found| CONFIGURATIONS.contains(&&found[1])) else { return };
    let parts: Vec<&str> = found[2].split(':').collect();
    if parts.len() < COORDINATE_PARTS {
        return;
    }
    let classpath = &found[1] == "classpath";
    let literal = !parts[2].contains('$');
    let flag = match (literal, locked && !classpath) {
        (false, _) => Flag::Undeterminable,
        (true, true) => Flag::Locked,
        (true, false) => Flag::None,
    };
    let kind = if classpath { DeclarationKind::Plugin } else { DeclarationKind::Dependency };
    out.push(declaration(kind, format!("{}:{}", parts[0], parts[1]), literal.then(|| parts[2].to_owned()), &found[1], file, line, flag));
}

fn script(text: &str, file: &str, locked: bool) -> Vec<Declaration> {
    let mut out = Vec::new();
    for (index, line) in text.split('\n').enumerate() {
        plugin(line, file, index + 1, &mut out);
        dependency(line, file, index + 1, locked, &mut out);
    }
    out
}

fn includes(settings: &str) -> Vec<String> {
    let (Ok(include), Ok(name)) = (Regex::new(r"(?m)\binclude\s*\(?([^)\n]*)"), Regex::new(QUOTED)) else { return Vec::new() };
    include
        .captures_iter(settings)
        .flat_map(|found| name.captures_iter(&found[1]).map(|quoted| quoted[1].strip_prefix(':').unwrap_or(&quoted[1]).replace(':', "/")).collect::<Vec<_>>())
        .collect()
}

impl BuildModelReader for GradleBuildReader {
    fn modules(&self, root: &Path, dir: &str) -> Result<Vec<String>, BuildFileError> {
        let mut modules = Vec::new();
        for name in SETTINGS {
            let file = paths::file(root, dir, name);
            if file.is_file() {
                let text = paths::read(&file, &paths::relative(dir, name))?;
                modules.extend(includes(&text).into_iter().map(|module| paths::relative(dir, &module)));
            }
        }
        Ok(modules)
    }

    fn read(&self, root: &Path, dir: &str) -> Result<BuildModel, BuildFileError> {
        let locked = paths::file(root, dir, "gradle.lockfile").is_file();
        let mut declarations = Vec::new();
        for name in SCRIPTS.into_iter().chain(SETTINGS) {
            let file = paths::file(root, dir, name);
            if file.is_file() {
                let shown = paths::relative(dir, name);
                log::debug!("event=build-policy-read-gradle file={shown}");
                declarations.extend(script(&paths::read(&file, &shown)?, &shown, locked));
            }
        }
        let catalog = paths::file(root, dir, CATALOG_FILE);
        if catalog.is_file() {
            declarations.extend(read_catalog(&catalog, &paths::relative(dir, CATALOG_FILE), locked)?);
        }
        let properties = paths::relative(dir, WRAPPER);
        let tools = wrapper::read(&root.join(&properties), &properties, "gradle", "gradle-")?.into_iter().collect();
        Ok(BuildModel { declarations, tools, ..BuildModel::default() })
    }
}

struct Version {
    text: Option<String>,
    undeterminable: bool,
}

fn literal(text: &str) -> Version {
    Version { text: Some(text.to_owned()), undeterminable: false }
}

fn read_catalog(path: &Path, file: &str, locked: bool) -> Result<Vec<Declaration>, BuildFileError> {
    let text = paths::read(path, file)?;
    let document = DeTable::parse(&text).map_err(|error| BuildFileError::new(file, &format!("not valid TOML: {}", error.message())))?;
    let toml = document.get_ref();
    let mut out = Vec::new();
    for (section, kind) in [("libraries", DeclarationKind::Dependency), ("plugins", DeclarationKind::Plugin)] {
        let Some(DeValue::Table(table)) = field(toml, section).map(Spanned::get_ref) else { continue };
        for key in keys(table) {
            let Some(entry) = field(table, key) else { continue };
            let version = catalog_version(toml, entry.get_ref());
            let pinnable = kind == DeclarationKind::Dependency && locked;
            let flag = match (version.undeterminable, pinnable) {
                (true, _) => Flag::Undeterminable,
                (false, true) => Flag::Locked,
                (false, false) => Flag::None,
            };
            out.push(declaration(kind, coordinate(key, entry.get_ref(), kind), version.text, "catalog", file, paths::line_at(&text, entry.span().start), flag));
        }
    }
    Ok(out)
}

fn coordinate(key: &str, entry: &DeValue<'_>, kind: DeclarationKind) -> String {
    match entry {
        DeValue::String(text) => {
            let parts: Vec<&str> = text.split(':').collect();
            if kind == DeclarationKind::Plugin || parts.len() < 2 { parts[0].to_owned() } else { format!("{}:{}", parts[0], parts[1]) }
        }
        DeValue::Table(details) => string(details, &["module"])
            .or_else(|| string(details, &["id"]))
            .map_or_else(|| format!("{}:{}", string(details, &["group"]).unwrap_or("null"), string(details, &["name"]).unwrap_or("null")), str::to_owned),
        _ => key.to_owned(),
    }
}

fn catalog_version(toml: &DeTable<'_>, entry: &DeValue<'_>) -> Version {
    match entry {
        DeValue::String(text) => text.split(':').nth(2).map_or(Version { text: None, undeterminable: false }, literal),
        DeValue::Table(details) => {
            if let Some(version) = string(details, &["version"]) {
                return literal(version);
            }
            match string(details, &["version", "ref"]) {
                Some(reference) => string(toml, &["versions", reference]).map_or(Version { text: None, undeterminable: true }, literal),
                None => Version { text: None, undeterminable: false },
            }
        }
        _ => Version { text: None, undeterminable: false },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plugins_with_a_version_are_declared_and_core_ones_are_not() {
        let found = script("plugins {\n  id(\"org.example.thing\") version \"1.0\"\n  id 'java'\n  id \"java\" version \"1\"\n  id(\"org.other\") version libs.versions.x\n  kotlin(\"jvm\") version \"2.0.0\"\n}", "build.gradle.kts", false);
        let summary: Vec<(String, Option<String>, usize, Flag)> = found.iter().map(|d| (d.name.clone(), d.version.clone(), d.line, d.flag)).collect();
        assert_eq!(
            summary,
            [
                ("org.example.thing".to_owned(), Some("1.0".to_owned()), 2, Flag::None),
                ("org.other".to_owned(), None, 5, Flag::Undeterminable),
                ("org.jetbrains.kotlin.jvm".to_owned(), Some("2.0.0".to_owned()), 6, Flag::None),
            ]
        );
    }

    #[test]
    fn dependencies_are_literal_or_undeterminable_and_locked_when_a_lockfile_exists() {
        let found = script("dependencies {\n  implementation(\"a:b:1.2\")\n  testImplementation 'c:d:${v}'\n  classpath(\"e:f:3\")\n  implementation(\"g:h\")\n  other(\"i:j:1\")\n}", "build.gradle", true);
        let summary: Vec<(String, DeclarationKind, Option<String>, Flag)> = found.iter().map(|d| (d.name.clone(), d.kind, d.version.clone(), d.flag)).collect();
        assert_eq!(
            summary,
            [
                ("a:b".to_owned(), DeclarationKind::Dependency, Some("1.2".to_owned()), Flag::Locked),
                ("c:d".to_owned(), DeclarationKind::Dependency, None, Flag::Undeterminable),
                ("e:f".to_owned(), DeclarationKind::Plugin, Some("3".to_owned()), Flag::None),
            ]
        );
    }

    #[test]
    fn settings_includes_become_member_directories() {
        assert_eq!(includes("include(\":app\", \":libs:core\")\ninclude 'plain'\nrootProject.name = 'x'"), ["app", "libs/core", "plain"]);
    }

    #[test]
    fn a_catalog_reads_versions_literal_referenced_and_missing() {
        let dir = std::env::temp_dir().join(format!("ward-catalog-{}", std::process::id()));
        assert!(std::fs::create_dir_all(&dir).is_ok());
        let path = dir.join("libs.versions.toml");
        let body = "[versions]\nok = \"2.0\"\n[libraries]\nstr = \"g:a:1.0\"\nbare = \"g:b\"\nmod = { module = \"g:c\", version = \"3\" }\nref = { group = \"g\", name = \"d\", version.ref = \"ok\" }\nbad = { module = \"g:e\", version.ref = \"nope\" }\nnone = { module = \"g:f\" }\n[plugins]\np = { id = \"org.p\", version = \"1\" }\nq = \"org.q:9\"\n";
        assert!(std::fs::write(&path, body).is_ok());
        let found = read_catalog(&path, "gradle/libs.versions.toml", true).unwrap_or_default();
        let summary: Vec<(String, Option<String>, Flag)> = found.iter().map(|d| (d.name.clone(), d.version.clone(), d.flag)).collect();
        assert_eq!(
            summary,
            [
                ("g:a".to_owned(), Some("1.0".to_owned()), Flag::Locked),
                ("g:b".to_owned(), None, Flag::Locked),
                ("g:c".to_owned(), Some("3".to_owned()), Flag::Locked),
                ("g:d".to_owned(), Some("2.0".to_owned()), Flag::Locked),
                ("g:e".to_owned(), None, Flag::Undeterminable),
                ("g:f".to_owned(), None, Flag::Locked),
                ("org.p".to_owned(), Some("1".to_owned()), Flag::None),
                ("org.q".to_owned(), None, Flag::None),
            ]
        );
        assert_eq!(found[0].line, 4);
        assert!(std::fs::write(&path, "= broken").is_ok());
        assert!(read_catalog(&path, "x", false).is_err());
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }
}
