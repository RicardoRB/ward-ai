//! The general architecture rules of `ward-architecture.toml`: which files a rule selects, the one
//! constraint it puts on them, and the rule body that carries them to the engine.

use super::glob::exclude_glob;
use crate::domain::regex::JavaRegex;
use ward_analysis_api::domain::error::InvalidArgument;

/// The rule that reads dependency edges (`must-not-depend-on`, `may-only-depend-on`,
/// `only-accessed-by`).
pub const DEPENDENCIES: &str = "ward:architecture/dependencies";
/// The rule of `file-name`.
pub const NAMING: &str = "ward:architecture/naming";
/// The rule of `must-be-in`.
pub const LOCATION: &str = "ward:architecture/location";
/// The rule of `unique-annotation-value`.
pub const UNIQUENESS: &str = "ward:architecture/unique-annotation-value";

/// The files a rule names: every listed kind must match, and an excluded path never does.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ArchitectureSelector {
    /// Globs of project-relative paths.
    pub paths: Vec<String>,
    /// Folder names the path must contain.
    pub directories: Vec<String>,
    /// Globs of paths left out.
    pub exclude_paths: Vec<String>,
    /// Package or module names outside the project (`must-not-depend-on` only).
    pub external: Vec<String>,
}

impl ArchitectureSelector {
    /// The selector, or why it cannot be one.
    ///
    /// # Errors
    /// Fails when it names nothing, holds an empty entry, an external name with `*`, or a glob that
    /// does not compile.
    pub fn new(paths: Vec<String>, directories: Vec<String>, exclude_paths: Vec<String>, external: Vec<String>) -> Result<Self, InvalidArgument> {
        if paths.is_empty() && directories.is_empty() && external.is_empty() {
            return Err(InvalidArgument::new("a selector needs paths or directories (or external, in must-not-depend-on)"));
        }
        if [&paths, &directories, &exclude_paths, &external].iter().any(|list| list.iter().any(String::is_empty)) {
            return Err(InvalidArgument::new("a selector entry must not be empty"));
        }
        if external.iter().any(|name| name.contains('*')) {
            return Err(InvalidArgument::new("an external name has no wildcard; a name also matches everything below it"));
        }
        for glob in paths.iter().chain(&exclude_paths) {
            exclude_glob(glob)?;
        }
        Ok(Self { paths, directories, exclude_paths, external })
    }

    /// Whether `path`, a project file, is selected.
    #[must_use]
    pub fn matches(&self, path: &str) -> bool {
        if self.paths.is_empty() && self.directories.is_empty() {
            return false;
        }
        (self.paths.is_empty() || any_glob(&self.paths, path))
            && (self.directories.is_empty() || self.directories.iter().any(|name| in_layer(path, name)))
            && !any_glob(&self.exclude_paths, path)
    }

    /// Whether the imported `name` is one of the external names or below one.
    #[must_use]
    pub fn matches_external(&self, name: &str) -> bool {
        self.external.iter().any(|entry| name == entry || [".", "/"].iter().any(|end| name.starts_with(&format!("{entry}{end}"))))
    }
}

fn any_glob(globs: &[String], path: &str) -> bool {
    globs.iter().filter_map(|glob| exclude_glob(glob).ok()).any(|regex: JavaRegex| regex.is_match(path))
}

/// Whether a folder of `path`, not its file name, is `layer`; Swift folders compare without case.
#[must_use]
pub fn in_layer(path: &str, layer: &str) -> bool {
    let fold = path.ends_with(".swift");
    let segments: Vec<&str> = path.split('/').collect();
    segments[..segments.len() - 1].iter().any(|segment| if fold { segment.eq_ignore_ascii_case(layer) } else { *segment == layer })
}

/// The constraint of a rule, by its key in the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConstraintKind {
    /// `must-not-depend-on`
    MustNotDependOn,
    /// `may-only-depend-on`
    MayOnlyDependOn,
    /// `only-accessed-by`
    OnlyAccessedBy,
    /// `file-name`
    FileName,
    /// `must-be-in`
    MustBeIn,
    /// `unique-annotation-value`
    UniqueAnnotationValue,
}

impl ConstraintKind {
    /// Every kind, in the order of the file's documentation.
    pub const ALL: [Self; 6] = [Self::MustNotDependOn, Self::MayOnlyDependOn, Self::OnlyAccessedBy, Self::FileName, Self::MustBeIn, Self::UniqueAnnotationValue];

    /// The key of the kind in the file.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::MustNotDependOn => "must-not-depend-on",
            Self::MayOnlyDependOn => "may-only-depend-on",
            Self::OnlyAccessedBy => "only-accessed-by",
            Self::FileName => "file-name",
            Self::MustBeIn => "must-be-in",
            Self::UniqueAnnotationValue => "unique-annotation-value",
        }
    }

    /// The kind of `key`, if it is one.
    #[must_use]
    pub fn of(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.key() == key)
    }

    /// The rule id that reports the kind.
    #[must_use]
    pub const fn rule_id(self) -> &'static str {
        match self {
            Self::FileName => NAMING,
            Self::MustBeIn => LOCATION,
            Self::UniqueAnnotationValue => UNIQUENESS,
            _ => DEPENDENCIES,
        }
    }

    /// Whether the kind reads dependency edges.
    #[must_use]
    pub const fn reads_edges(self) -> bool {
        matches!(self, Self::MustNotDependOn | Self::MayOnlyDependOn | Self::OnlyAccessedBy)
    }
}

/// What a rule requires of its files: a target selector, or a file name glob for `file-name`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConstraintValue {
    /// The files (or external names) of the constraint.
    Target(ArchitectureSelector),
    /// The glob a file name must match.
    FileName(String),
    /// The annotation whose value must be unique among the selected classes.
    UniqueAnnotation(UniqueAnnotation),
}

/// The constraint `unique-annotation-value`: among the selected classes, the value of an
/// annotation's attribute is used by at most one class (JPA tables: `@Table(name)` of `@Entity`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UniqueAnnotation {
    /// Simple name of the annotation that carries the value; its package is not compared.
    pub annotation: String,
    /// The attribute read, `value` when the file names none.
    pub attribute: String,
    /// Annotation a class must also carry to be checked; none means the class carries `annotation`.
    pub requires: Option<String>,
    /// Whether a checked class without the value is identified by its simple class name.
    pub default_class_name: bool,
}

/// One `[[rule]]` of the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchitectureRule {
    /// The rule's unique name.
    pub name: String,
    /// The files it constrains.
    pub select: ArchitectureSelector,
    /// Its constraint.
    pub kind: ConstraintKind,
    /// What the constraint names.
    pub value: ConstraintValue,
    /// Why the rule exists.
    pub because: String,
    /// Whether selecting no file is fine.
    pub allow_empty: bool,
}

impl ArchitectureRule {
    /// The finding message of `problem`.
    #[must_use]
    pub fn message(&self, problem: &str) -> String {
        format!("{}: {problem}, because {}", self.name, self.because)
    }

    /// The target selector; none for `file-name`.
    #[must_use]
    pub const fn target(&self) -> Option<&ArchitectureSelector> {
        match &self.value {
            ConstraintValue::Target(target) => Some(target),
            ConstraintValue::FileName(_) | ConstraintValue::UniqueAnnotation(_) => None,
        }
    }
}

/// The rule body of `rules`: one line per rule, tab-separated fields.
#[must_use]
pub fn encode(rules: &[ArchitectureRule]) -> String {
    rules.iter().map(line).collect::<Vec<_>>().join("\n")
}

/// The rules of `body`; a line that is not one is left out.
#[must_use]
pub fn decode(body: &str) -> Vec<ArchitectureRule> {
    if body.is_empty() {
        return Vec::new();
    }
    body.split('\n').filter_map(rule).collect()
}

fn line(rule: &ArchitectureRule) -> String {
    let value = match &rule.value {
        ConstraintValue::Target(target) => selector(target),
        ConstraintValue::FileName(glob) => escape(glob),
        ConstraintValue::UniqueAnnotation(unique) => unique_line(unique),
    };
    [escape(&rule.name), escape(&rule.because), rule.allow_empty.to_string(), rule.kind.key().to_owned(), selector(&rule.select), value].join("\t")
}

fn rule(line: &str) -> Option<ArchitectureRule> {
    let fields: Vec<&str> = line.split('\t').collect();
    let [name, because, allow_empty, kind, select, value] = fields[..] else { return None };
    let kind = ConstraintKind::of(kind)?;
    let value = match kind {
        ConstraintKind::FileName => ConstraintValue::FileName(unescape(value)),
        ConstraintKind::UniqueAnnotationValue => ConstraintValue::UniqueAnnotation(parse_unique(value)?),
        _ => ConstraintValue::Target(parse_selector(value)?),
    };
    Some(ArchitectureRule { name: unescape(name), select: parse_selector(select)?, kind, value, because: unescape(because), allow_empty: allow_empty == "true" })
}

fn unique_line(unique: &UniqueAnnotation) -> String {
    [escape(&unique.annotation), escape(&unique.attribute), unique.requires.as_deref().map(escape).unwrap_or_default(), unique.default_class_name.to_string()].join(";")
}

fn parse_unique(text: &str) -> Option<UniqueAnnotation> {
    let [annotation, attribute, requires, default] = <[&str; 4]>::try_from(text.split(';').collect::<Vec<_>>()).ok()?;
    Some(UniqueAnnotation { annotation: unescape(annotation), attribute: unescape(attribute), requires: (!requires.is_empty()).then(|| unescape(requires)), default_class_name: default == "true" })
}

fn selector(selector: &ArchitectureSelector) -> String {
    [&selector.paths, &selector.directories, &selector.exclude_paths, &selector.external]
        .iter()
        .map(|items| items.iter().map(|item| escape(item)).collect::<Vec<_>>().join(","))
        .collect::<Vec<_>>()
        .join(";")
}

fn parse_selector(text: &str) -> Option<ArchitectureSelector> {
    let lists: Vec<Vec<String>> = text.split(';').map(|list| if list.is_empty() { Vec::new() } else { list.split(',').map(unescape).collect() }).collect();
    let [paths, directories, exclude_paths, external] = <[Vec<String>; 4]>::try_from(lists).ok()?;
    ArchitectureSelector::new(paths, directories, exclude_paths, external).ok()
}

/// Escapes the separators of the body, so any text survives a round trip.
fn escape(text: &str) -> String {
    text.replace('%', "%25").replace('\t', "%09").replace('\n', "%0A").replace(';', "%3B").replace(',', "%2C")
}

fn unescape(text: &str) -> String {
    text.replace("%2C", ",").replace("%3B", ";").replace("%0A", "\n").replace("%09", "\t").replace("%25", "%")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| (*item).to_owned()).collect()
    }

    #[test]
    fn a_selector_matches_paths_directories_and_exclusions_together() {
        let selector = ArchitectureSelector::new(strings(&["src/**"]), strings(&["domain"]), strings(&["**/Generated*.java"]), Vec::new()).unwrap();
        assert!(selector.matches("src/shop/domain/Order.java"));
        assert!(!selector.matches("src/shop/domain/GeneratedOrder.java"));
        assert!(!selector.matches("src/shop/domain.java"));
        assert!(!selector.matches("lib/shop/domain/Order.java"));
        let external = ArchitectureSelector::new(Vec::new(), Vec::new(), Vec::new(), strings(&["org.springframework"])).unwrap();
        assert!(external.matches_external("org.springframework.web") && external.matches_external("org.springframework"));
        assert!(!external.matches_external("org.springframeworkx") && !external.matches("anything"));
    }

    #[test]
    fn a_selector_that_names_nothing_or_holds_a_bad_entry_is_refused() {
        assert_eq!(ArchitectureSelector::new(Vec::new(), Vec::new(), strings(&["x"]), Vec::new()).unwrap_err().to_string(), "a selector needs paths or directories (or external, in must-not-depend-on)");
        assert!(ArchitectureSelector::new(strings(&["{a"]), Vec::new(), Vec::new(), Vec::new()).is_err());
        assert!(ArchitectureSelector::new(Vec::new(), Vec::new(), Vec::new(), strings(&["org.*"])).is_err());
    }

    #[test]
    fn rules_survive_the_body_with_any_text() {
        let select = ArchitectureSelector::new(strings(&["a,b;c"]), strings(&["domain"]), Vec::new(), Vec::new()).unwrap();
        let rules = vec![
            ArchitectureRule { name: "pure, %really%".to_owned(), select: select.clone(), kind: ConstraintKind::MustNotDependOn, value: ConstraintValue::Target(select.clone()), because: "tab\there".to_owned(), allow_empty: true },
            ArchitectureRule { name: "unique".to_owned(), select: select.clone(), kind: ConstraintKind::UniqueAnnotationValue, value: ConstraintValue::UniqueAnnotation(UniqueAnnotation { annotation: "Table".to_owned(), attribute: "name".to_owned(), requires: Some("Entity".to_owned()), default_class_name: true }), because: "b".to_owned(), allow_empty: false },
            ArchitectureRule { name: "named".to_owned(), select, kind: ConstraintKind::FileName, value: ConstraintValue::FileName("*Service.java".to_owned()), because: "b".to_owned(), allow_empty: false },
        ];
        assert_eq!(decode(&encode(&rules)), rules);
    }
}
