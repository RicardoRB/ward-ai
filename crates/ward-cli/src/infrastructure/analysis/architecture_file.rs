//! Reads `ward-architecture.toml`, the general architecture rules of a project, with the problems
//! 0.12.x's `ArchitectureFileReader`, `ArchitectureRuleReader` and `ArchitectureSelectorReader`
//! report.

use crate::application::analysis::ArchitectureFile;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use toml::{Table, Value};
use ward_analysis_engine::domain::rule::architecture::{ArchitectureRule, ArchitectureSelector, ConstraintKind, ConstraintValue, UniqueAnnotation};
use ward_analysis_engine::domain::rule::exclude_glob;

/// The file read when a check names none.
pub const DEFAULT_NAME: &str = "ward-architecture.toml";
const SELECTOR_KEYS: [&str; 4] = ["paths", "directories", "exclude-paths", "external"];
const EXTERNAL: &str = "external";
const UNIQUE_KEYS: [&str; 4] = ["annotation", "attribute", "requires-annotation", "default-class-name"];

/// The architecture file `relative` (default [`DEFAULT_NAME`]) under `root`: none when the default
/// file does not exist.
pub fn read(root: &Path, relative: Option<&str>) -> Option<ArchitectureFile> {
    let name = relative.unwrap_or(DEFAULT_NAME);
    let path = root.join(name);
    if crate::domain::paths::normalize(&path).strip_prefix(crate::domain::paths::normalize(root)).is_err() {
        return Some(ArchitectureFile::unusable(name, "the file must stay inside the project"));
    }
    if !path.is_file() {
        return relative.map(|_| ArchitectureFile::unusable(name, "the file does not exist"));
    }
    log::debug!("event=architecture-file-read file={name}");
    Some(fs::read_to_string(&path).map_or_else(|_| ArchitectureFile::unusable(name, "the file could not be read"), |text| parse(name, &text)))
}

/// The rules of `text`, the content of the file `name`; with a problem, none.
pub fn parse(name: &str, text: &str) -> ArchitectureFile {
    let mut reader = Problems { file: name.to_owned(), all: Vec::new() };
    let table = match text.parse::<Table>() {
        Ok(table) => table,
        Err(error) => {
            let at = error.span().map_or_else(|| "an unknown position".to_owned(), |span| position(text, span.start));
            reader.add(&format!("not valid TOML at {at}: {}", error.message()));
            return ArchitectureFile { name: name.to_owned(), rules: Vec::new(), problems: reader.all };
        }
    };
    for key in table.keys().filter(|key| !["version", "rule"].contains(&key.as_str())) {
        reader.at("", key, "unknown key; expected [version, rule]");
    }
    if table.get("version").and_then(Value::as_integer) != Some(1) {
        reader.at("", "version", &format!("expected 1, got {}", table.get("version").map_or_else(|| "null".to_owned(), shown)));
    }
    let rules = reader.rules(&table);
    let rules = if reader.all.is_empty() { rules } else { Vec::new() };
    ArchitectureFile { name: name.to_owned(), rules, problems: reader.all }
}

fn position(text: &str, offset: usize) -> String {
    let before = &text[..offset.min(text.len())];
    let line = before.matches('\n').count() + 1;
    let column = before.rsplit('\n').next().map_or(0, |last| last.chars().count()) + 1;
    format!("line {line}, column {column}")
}

fn shown(value: &Value) -> String {
    value.as_str().map_or_else(|| value.to_string(), str::to_owned)
}

struct Problems {
    file: String,
    all: Vec<String>,
}

/// Collecting the problems and reading the `[[rule]]` tables with their constraint.
impl Problems {
    fn add(&mut self, detail: &str) {
        self.all.push(format!("{}: {detail}", self.file));
    }

    fn at(&mut self, rule: &str, key: &str, detail: &str) {
        let rule = if rule.is_empty() { String::new() } else { format!(" rule '{rule}'") };
        let key = if key.is_empty() { String::new() } else { format!(" {key}") };
        self.all.push(format!("{}:{rule}{key}: {detail}", self.file));
    }

    fn rules(&mut self, toml: &Table) -> Vec<ArchitectureRule> {
        let Some(value) = toml.get("rule") else { return Vec::new() };
        let Some(tables) = value.as_array().filter(|items| items.iter().all(Value::is_table)) else {
            self.at("", "rule", "expected [[rule]] tables");
            return Vec::new();
        };
        let mut names = BTreeSet::new();
        tables.iter().enumerate().filter_map(|(index, table)| self.rule(table.as_table()?, index, &mut names)).collect()
    }

    fn rule(&mut self, table: &Table, index: usize, names: &mut BTreeSet<String>) -> Option<ArchitectureRule> {
        let before = self.all.len();
        let label = table.get("name").and_then(Value::as_str).map_or_else(|| format!("#{}", index + 1), str::to_owned);
        for key in table.keys().filter(|key| !["name", "select", "because", "allow-empty"].contains(&key.as_str()) && ConstraintKind::of(key).is_none()) {
            self.at(&label, key, &format!("unknown key; expected [name, select, {}, because, allow-empty]", kinds()));
        }
        let name = self.text(table, &label, "name");
        if name.as_ref().is_some_and(|name| !names.insert(name.clone())) {
            self.at(&label, "name", "the name is used by another rule");
        }
        let because = self.text(table, &label, "because");
        let allow_empty = self.allow_empty(table, &label);
        let select = self.selector(table, &label, "select", false);
        let constraint = self.constraint(table, &label);
        if self.all.len() > before {
            return None;
        }
        let (kind, value) = constraint?;
        let rule = ArchitectureRule { name: name?, select: select?, kind, value, because: because?, allow_empty };
        let unbound = rule.unbound_captures();
        if !unbound.is_empty() {
            let names: Vec<String> = unbound.iter().map(|name| format!("{{{name}}}")).collect();
            self.at(&label, kind.key(), &format!("{} not captured by select; capture a name in select paths or directories before using it", names.join(", ")));
            return None;
        }
        Some(rule)
    }

    fn constraint(&mut self, table: &Table, label: &str) -> Option<(ConstraintKind, ConstraintValue)> {
        let found: Vec<ConstraintKind> = table.keys().filter_map(|key| ConstraintKind::of(key)).collect();
        let [kind] = found[..] else {
            if found.is_empty() {
                self.at(label, "constraint", &format!("expected one of [{}]", kinds()));
            } else {
                let keys: Vec<&str> = found.iter().map(|kind| kind.key()).collect();
                self.at(label, &format!("[{}]", keys.join(", ")), &format!("a rule has exactly one constraint, got {}", found.len()));
            }
            return None;
        };
        if kind == ConstraintKind::FileName {
            let glob = self.text(table, label, kind.key())?;
            return self.file_name(label, kind.key(), &glob).then_some((kind, ConstraintValue::FileName(glob)));
        }
        if kind == ConstraintKind::UniqueAnnotationValue {
            return self.unique_annotation(table, label).map(|unique| (kind, ConstraintValue::UniqueAnnotation(unique)));
        }
        let target = self.selector(table, label, kind.key(), kind == ConstraintKind::MustNotDependOn)?;
        Some((kind, ConstraintValue::Target(target)))
    }
}

/// Reading the selectors and the values of one rule: names, strings, globs and flags.
impl Problems {
    fn selector(&mut self, parent: &Table, label: &str, key: &str, external_allowed: bool) -> Option<ArchitectureSelector> {
        let Some(table) = parent.get(key).and_then(Value::as_table) else {
            self.at(label, key, if parent.contains_key(key) { "expected a table" } else { "required" });
            return None;
        };
        let before = self.all.len();
        for name in table.keys().filter(|name| !SELECTOR_KEYS.contains(&name.as_str())) {
            self.at(label, &format!("{key}.{name}"), &format!("unknown key; expected [{}]", SELECTOR_KEYS.join(", ")));
        }
        let paths = self.strings(table, label, key, "paths");
        let directories = self.strings(table, label, key, "directories");
        let excluded = self.strings(table, label, key, "exclude-paths");
        let external = self.strings(table, label, key, EXTERNAL);
        if external.iter().any(|name| name.contains('*')) {
            self.at(label, &format!("{key}.{EXTERNAL}"), "expected package or module names without '*'; a name also matches everything below it");
        }
        if !external_allowed && table.contains_key(EXTERNAL) {
            self.at(label, &format!("{key}.{EXTERNAL}"), "external is read in must-not-depend-on only");
        }
        if self.all.len() > before {
            return None;
        }
        ArchitectureSelector::new(paths, directories, excluded, external).map_err(|error| self.at(label, key, &error.to_string())).ok()
    }

    fn unique_annotation(&mut self, parent: &Table, label: &str) -> Option<UniqueAnnotation> {
        let key = ConstraintKind::UniqueAnnotationValue.key();
        let Some(table) = parent.get(key).and_then(Value::as_table) else {
            self.at(label, key, "expected a table");
            return None;
        };
        let before = self.all.len();
        for name in table.keys().filter(|name| !UNIQUE_KEYS.contains(&name.as_str())) {
            self.at(label, &format!("{key}.{name}"), &format!("unknown key; expected [{}]", UNIQUE_KEYS.join(", ")));
        }
        let annotation = self.name(table, label, key, "annotation", None);
        let attribute = self.name(table, label, key, "attribute", Some("value"));
        let requires = table.contains_key("requires-annotation").then(|| self.name(table, label, key, "requires-annotation", None)).flatten();
        let default_class_name = match table.get("default-class-name") {
            None => false,
            Some(value) => value.as_bool().unwrap_or_else(|| {
                self.at(label, &format!("{key}.default-class-name"), "expected true or false");
                false
            }),
        };
        (self.all.len() == before).then_some(UniqueAnnotation { annotation: annotation?, attribute: attribute?, requires, default_class_name })
    }

    /// A simple Java or Kotlin name (no package) under `parent`, or `default` when absent.
    fn name(&mut self, table: &Table, label: &str, parent: &str, key: &str, default: Option<&str>) -> Option<String> {
        let at = format!("{parent}.{key}");
        let Some(value) = table.get(key) else {
            if default.is_none() {
                self.at(label, &at, "required");
            }
            return default.map(str::to_owned);
        };
        let name = value.as_str().filter(|text| !text.is_empty() && text.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$'));
        if name.is_none() {
            self.at(label, &at, "expected a simple name without a package");
        }
        name.map(str::to_owned)
    }

    fn strings(&mut self, table: &Table, label: &str, parent: &str, key: &str) -> Vec<String> {
        let Some(value) = table.get(key) else { return Vec::new() };
        let at = format!("{parent}.{key}");
        let values: Option<Vec<String>> = value.as_array().and_then(|items| items.iter().map(|item| item.as_str().filter(|text| !text.is_empty()).map(str::to_owned)).collect());
        let Some(values) = values else {
            self.at(label, &at, "expected a list of non-empty strings");
            return Vec::new();
        };
        if key != EXTERNAL {
            for glob in &values {
                self.compiles(label, &at, glob);
            }
        }
        values
    }

    fn file_name(&mut self, label: &str, key: &str, glob: &str) -> bool {
        if glob.contains('/') {
            self.at(label, key, &format!("expected a file name pattern without '/', got \"{glob}\""));
            return false;
        }
        self.compiles(label, key, glob)
    }

    fn compiles(&mut self, label: &str, key: &str, glob: &str) -> bool {
        exclude_glob(glob).map_err(|error| self.at(label, key, &format!("not a valid glob \"{glob}\": {error}"))).is_ok()
    }

    fn text(&mut self, table: &Table, label: &str, key: &str) -> Option<String> {
        let value = table.get(key).and_then(Value::as_str).filter(|text| !text.trim().is_empty());
        if value.is_none() {
            self.at(label, key, if table.contains_key(key) { "expected a non-empty string" } else { "required" });
        }
        value.map(str::to_owned)
    }

    fn allow_empty(&mut self, table: &Table, label: &str) -> bool {
        let Some(value) = table.get("allow-empty") else { return false };
        value.as_bool().unwrap_or_else(|| {
            self.at(label, "allow-empty", "expected true or false");
            false
        })
    }
}

fn kinds() -> String {
    ConstraintKind::ALL.iter().map(|kind| kind.key()).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn problems(text: &str) -> Vec<String> {
        parse(DEFAULT_NAME, text).problems
    }

    const RULE: &str = "version = 1\n[[rule]]\nname = \"domain-is-pure\"\nselect = { directories = [\"domain\"] }\nmust-not-depend-on = { directories = [\"infrastructure\"], external = [\"org.springframework\"] }\nbecause = \"the domain must not know its adapters\"\n";

    #[test]
    fn a_rule_is_read_with_its_selectors() {
        let file = parse(DEFAULT_NAME, RULE);
        assert!(file.problems.is_empty(), "{:?}", file.problems);
        let rule = &file.rules[0];
        assert_eq!((rule.name.as_str(), rule.kind, rule.allow_empty), ("domain-is-pure", ConstraintKind::MustNotDependOn, false));
        assert_eq!(rule.target().map(|target| target.external.clone()), Some(vec!["org.springframework".to_owned()]));
    }

    const UNIQUE: &str = "version = 1\n[[rule]]\nname = \"u\"\nselect = { paths = [\"src/**\"] }\nunique-annotation-value = ";

    #[test]
    fn a_unique_annotation_value_rule_is_read_with_its_defaults() {
        let file = parse(DEFAULT_NAME, &format!("{UNIQUE}{{ annotation = \"Table\", attribute = \"name\", requires-annotation = \"Entity\", default-class-name = true }}\nbecause = \"b\"\n"));
        assert!(file.problems.is_empty(), "{:?}", file.problems);
        let ConstraintValue::UniqueAnnotation(unique) = &file.rules[0].value else { panic!("not a unique annotation rule") };
        assert_eq!((unique.annotation.as_str(), unique.attribute.as_str(), unique.requires.as_deref(), unique.default_class_name), ("Table", "name", Some("Entity"), true));
        let minimal = parse(DEFAULT_NAME, &format!("{UNIQUE}{{ annotation = \"Table\" }}\nbecause = \"b\"\n"));
        let ConstraintValue::UniqueAnnotation(unique) = &minimal.rules[0].value else { panic!("not a unique annotation rule") };
        assert_eq!((unique.attribute.as_str(), unique.requires.as_deref(), unique.default_class_name), ("value", None, false));
    }

    #[test]
    fn a_unique_annotation_value_rule_with_a_bad_table_is_a_problem() {
        let with = |value: &str| problems(&format!("{UNIQUE}{value}\nbecause = \"b\"\n"));
        assert_eq!(with("{ }"), ["ward-architecture.toml: rule 'u' unique-annotation-value.annotation: required"]);
        assert_eq!(with("{ annotation = \"a.b.Table\" }"), ["ward-architecture.toml: rule 'u' unique-annotation-value.annotation: expected a simple name without a package"]);
        assert_eq!(with("{ annotation = \"Table\", default-class-name = 1 }"), ["ward-architecture.toml: rule 'u' unique-annotation-value.default-class-name: expected true or false"]);
        assert!(with("{ annotation = \"Table\", other = 1 }")[0].contains("unique-annotation-value.other: unknown key; expected [annotation, attribute, requires-annotation, default-class-name]"));
        assert_eq!(with("3"), ["ward-architecture.toml: rule 'u' unique-annotation-value: expected a table"]);
    }

    #[test]
    fn a_capture_of_the_selector_is_read_and_one_the_selector_lacks_is_refused() {
        let ok = "version = 1\n[[rule]]\nname = \"r\"\nselect = { paths = [\"app/{feature}/**\"] }\nonly-accessed-by = { paths = [\"app/{feature}/**\"] }\nbecause = \"{feature}\"\n";
        assert!(problems(ok).is_empty());
        let bad = ok.replace("only-accessed-by = { paths = [\"app/{feature}/**\"] }", "only-accessed-by = { paths = [\"app/{feature}/{other}/**\"] }");
        assert_eq!(problems(&bad), ["ward-architecture.toml: rule 'r' only-accessed-by: {other} not captured by select; capture a name in select paths or directories before using it"]);
        let name = ok.replace("only-accessed-by = { paths = [\"app/{feature}/**\"] }", "file-name = \"{nope}*.java\"");
        assert_eq!(problems(&name).len(), 1);
    }

    #[test]
    fn the_shape_of_the_file_is_checked_as_0_12_x_checks_it() {
        assert!(problems("version = = 1\n")[0].starts_with("ward-architecture.toml: not valid TOML at line 1, column "));
        assert_eq!(problems("version = 1\ncommand = [\"rm\"]\n"), ["ward-architecture.toml: command: unknown key; expected [version, rule]"]);
        assert_eq!(problems("version = 2\n"), ["ward-architecture.toml: version: expected 1, got 2"]);
        assert_eq!(problems(""), ["ward-architecture.toml: version: expected 1, got null"]);
        assert_eq!(problems("version = 1\nrule = 3\n"), ["ward-architecture.toml: rule: expected [[rule]] tables"]);
    }

    #[test]
    fn a_rule_with_bad_keys_names_the_rule_and_the_key() {
        let bad = "version = 1\n[[rule]]\nname = \"r\"\nselect = { directories = [\"a\"], external = [\"x\"] }\nfile-name = \"a/b\"\nbecause = \"\"\nallow-empty = 1\n";
        assert_eq!(
            problems(bad),
            [
                "ward-architecture.toml: rule 'r' because: expected a non-empty string",
                "ward-architecture.toml: rule 'r' allow-empty: expected true or false",
                "ward-architecture.toml: rule 'r' select.external: external is read in must-not-depend-on only",
                "ward-architecture.toml: rule 'r' file-name: expected a file name pattern without '/', got \"a/b\"",
            ]
        );
        let none = "version = 1\n[[rule]]\nselect = { paths = [\"{a\"] }\nmust-be-in = { directories = [\"b\"] }\nfile-name = \"*.java\"\nbecause = \"x\"\n";
        assert_eq!(
            problems(none),
            [
                "ward-architecture.toml: rule '#1' name: required",
                "ward-architecture.toml: rule '#1' select.paths: not a valid glob \"{a\": unbalanced braces",
                "ward-architecture.toml: rule '#1' [must-be-in, file-name]: a rule has exactly one constraint, got 2",
            ]
        );
        assert_eq!(problems(&format!("{RULE}{}", &RULE[12..])), ["ward-architecture.toml: rule 'domain-is-pure' name: the name is used by another rule"]);
    }

    #[test]
    fn the_default_file_is_optional_and_a_named_one_is_not() {
        let root = std::env::temp_dir().join(format!("ward-architecture-file-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        assert_eq!(read(&root, None), None);
        assert_eq!(read(&root, Some("x.toml")).unwrap().problems, ["x.toml: the file does not exist"]);
        assert_eq!(read(&root, Some("../x.toml")).unwrap().problems, ["../x.toml: the file must stay inside the project"]);
        fs::write(root.join(DEFAULT_NAME), RULE).unwrap();
        assert_eq!(read(&root, None).unwrap().rules.len(), 1);
        fs::remove_dir_all(&root).unwrap();
    }
}
