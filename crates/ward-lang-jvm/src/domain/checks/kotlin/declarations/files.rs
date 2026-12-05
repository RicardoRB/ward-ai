//! The checks that compare a file's declarations with its path.
use super::{child, fill};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, text, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

const MISSING_ROOT: &str = "The package declaration is missing the root package";
const MISMATCH: &str = "The package declaration does not match the actual file location.";
const NAME: &str = "simpleIdentifier";
const TYPE_ALIAS: &str = "typeAlias";
const TYPES: [&str; 2] = ["classDeclaration", "objectDeclaration"];
const DECLARATIONS: [&str; 5] = [
    "classDeclaration",
    "objectDeclaration",
    "functionDeclaration",
    "propertyDeclaration",
    TYPE_ALIAS,
];
const TARGETS: [&str; 10] = [
    "ios", "android", "js", "jvm", "native", "iosArm64", "iosX64", "macosX64", "mingwX64",
    "linuxX64",
];

/// Reports a Kotlin package declaration that does not match the directory of its file, as
/// detekt's `invalid-package-declaration` does. The package minus the root package must be the end
/// of the file's directory path. A file without a path is not checked.
pub struct KotlinPackageDirectoryCheck {
    /// The root package that the directories leave out.
    pub root_package: String,
    /// Whether a package must start with the root package.
    pub require_root: bool,
}

impl RuleCheck for KotlinPackageDirectoryCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let path = unit.path();
        if path.is_empty() {
            return Vec::new();
        }
        visits(root, &|kind| kind == "packageHeader")
            .into_iter()
            .filter_map(|visit| self.check_package(visit.node, path))
            .collect()
    }
}

impl KotlinPackageDirectoryCheck {
    fn check_package(&self, header: &SyntaxNode, path: &str) -> Option<RuleMatch> {
        let package: String = child(header, "identifier")
            .map(text)
            .unwrap_or_default()
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        if package.is_empty() {
            return None;
        }
        if self.require_root && !package.starts_with(&self.root_package) {
            return Some(RuleMatch::at(header.span, MISSING_ROOT));
        }
        let expected = self.relative_segments(&package);
        (!expected.is_empty() && !directories(path).ends_with(&expected))
            .then(|| RuleMatch::at(header.span, MISMATCH))
    }

    fn relative_segments<'a>(&self, package: &'a str) -> Vec<&'a str> {
        let rest = package
            .strip_prefix(self.root_package.as_str())
            .unwrap_or(package);
        let trimmed = rest.strip_prefix('.').unwrap_or(rest);
        if trimmed.is_empty() {
            Vec::new()
        } else {
            trimmed.split('.').collect()
        }
    }
}

fn directories(path: &str) -> Vec<&str> {
    path.rfind('/')
        .map(|slash| path[..slash].split('/').collect())
        .unwrap_or_default()
}

/// Reports a Kotlin file whose only public top-level class or object has another name, as
/// detekt's `matching-declaration-name` does. The file name loses its `.kt` suffix and a
/// multiplatform target suffix such as `.jvm`. A file without a path is not checked.
pub struct KotlinMatchingDeclarationNameCheck {
    /// Whether the class must be the first declaration of the file.
    pub must_be_first: bool,
    /// The message; `{value}` is the expected name.
    pub message: String,
}

impl RuleCheck for KotlinMatchingDeclarationNameCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let path = unit.path();
        if path.is_empty() {
            return Vec::new();
        }
        let name = file_name_without_suffix(path.rsplit('/').next().unwrap_or(path));
        visits(root, &|kind| kind == "kotlinFile")
            .into_iter()
            .filter_map(|visit| self.check_file(visit.node, &name))
            .collect()
    }
}

impl KotlinMatchingDeclarationNameCheck {
    fn check_file(&self, file: &SyntaxNode, file_name: &str) -> Option<RuleMatch> {
        let declarations: Vec<&SyntaxNode> = file
            .children
            .iter()
            .filter(|c| c.kind == "topLevelObject")
            .flat_map(|top| &top.children)
            .filter(|c| DECLARATIONS.contains(&c.kind.as_str()))
            .collect();
        let public_types: Vec<&&SyntaxNode> = declarations
            .iter()
            .filter(|d| TYPES.contains(&d.kind.as_str()) && !is_private(d))
            .collect();
        let [only] = public_types.as_slice() else {
            return None;
        };
        if (self.must_be_first && !std::ptr::eq(declarations[0], **only))
            || has_type_alias(&declarations, file_name)
        {
            return None;
        }
        let name = child(only, NAME)?;
        (text(name) != file_name)
            .then(|| RuleMatch::at(name.span, fill(&self.message, file_name, "")))
    }
}

fn is_private(declaration: &SyntaxNode) -> bool {
    child(declaration, "modifierList").is_some_and(|m| text(m).contains("private"))
}

fn has_type_alias(declarations: &[&SyntaxNode], name: &str) -> bool {
    declarations
        .iter()
        .filter(|d| d.kind == TYPE_ALIAS)
        .any(|d| child(d, NAME).is_some_and(|n| text(n) == name))
}

fn file_name_without_suffix(file_name: &str) -> String {
    let base = file_name.strip_suffix(".kts").unwrap_or(file_name);
    let name = base.strip_suffix(".kt").unwrap_or(base);
    match name.rfind('.') {
        Some(dot) if TARGETS.contains(&&name[dot + 1..]) => name[..dot].to_owned(),
        _ => name.to_owned(),
    }
}
