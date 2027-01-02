//! `attribute-string-literal-unparsable`: the string argument of `Guid`, `AssemblyVersion` or
//! `AssemblyFileVersion` that is not a GUID or a version, which the attribute keeps as text and a
//! tool parses later. The attribute must be named with its namespace or have the file import it,
//! and the argument must be a plain literal; a class of the file with the same name hides it. An empty string, a version with a wildcard and the
//! `{0x...}` GUID form are not decided.

use super::library::string_literal;
use crate::domain::syntax::{child, children, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("attribute-string-literal-unparsable", (KINDS, &[FactKind::Type], find)),
];

/// The children of `using Name;`.
const USING_DIRECTIVE_PARTS: usize = 3;

/// The hexadecimal digits of a GUID written without dashes.
const GUID_DIGITS: usize = 32;

/// The hexadecimal digits of each dash-separated group of a GUID.
const GUID_GROUP_DIGITS: [usize; 5] = [8, 4, 4, 4, 12];

/// The fewest and the most numbers of an assembly version.
const MIN_VERSION_PARTS: usize = 2;
const MAX_VERSION_PARTS: usize = 4;

pub(super) const KINDS: &[&str] = &["attribute"];

#[derive(Clone, Copy)]
enum Format {
    Guid,
    Version,
}

/// The attributes this reads: the name without `Attribute`, its namespace and what its string holds.
const ATTRIBUTES: [(&str, &str, Format); 3] = [
    ("Guid", "System.Runtime.InteropServices", Format::Guid),
    ("AssemblyVersion", "System.Reflection", Format::Version),
    ("AssemblyFileVersion", "System.Reflection", Format::Version),
];

/// What the file brings into scope: the namespaces it imports and the classes it declares.
#[derive(Default)]
struct Scope {
    imports: Vec<String>,
    classes: Vec<String>,
}

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    // The rule reads no fact itself; with no fact at all the file is not part of a project the facts know.
    if types.is_empty() && types.project().is_none() {
        return Vec::new();
    }
    let mut scope = Scope::default();
    read_scope(root, &mut scope);
    let mut found = Vec::new();
    visit(root, &scope, &mut found);
    found
}

fn read_scope(node: &SyntaxNode, scope: &mut Scope) {
    if node.kind == "using_directive" && node.children.len() == USING_DIRECTIVE_PARTS {
        scope.imports.extend(child(node, "namespace_or_type_name").map(text));
    }
    if node.kind == "class_declaration" {
        scope.classes.extend(child(node, "identifier").map(text));
    }
    node.children.iter().for_each(|c| read_scope(c, scope));
}

fn visit(node: &SyntaxNode, scope: &Scope, found: &mut Vec<Span>) {
    if node.kind == "attribute" && unparsable(node, scope) {
        found.push(node.span);
    }
    node.children.iter().for_each(|c| visit(c, scope, found));
}

fn unparsable(attribute: &SyntaxNode, scope: &Scope) -> bool {
    let Some(written) = child(attribute, "attribute_name").map(text) else { return false };
    let (namespace, short) = written.rsplit_once('.').map_or(("", written.as_str()), |(n, s)| (n, s));
    let short = short.strip_suffix("Attribute").unwrap_or(short);
    let Some((_, home, format)) = ATTRIBUTES.iter().find(|(name, _, _)| *name == short) else { return false };
    let own = scope.classes.iter().any(|class| class == short || class.strip_suffix("Attribute") == Some(short));
    let known = !own && if namespace.is_empty() { scope.imports.iter().any(|i| i == home) } else { namespace == *home };
    known && first_literal(attribute).is_some_and(|value| !value.is_empty() && !value.contains('\\') && !parses(*format, &value))
}

/// The text of the first argument, when it is a positional string literal.
fn first_literal(attribute: &SyntaxNode) -> Option<String> {
    let first = children(child(attribute, "attribute_arguments")?, "attribute_argument").next()?;
    if child(first, "identifier").is_some() {
        return None;
    }
    string_literal(first.children.last()?)
}

fn parses(format: Format, value: &str) -> bool {
    match format {
        Format::Guid => is_guid(value),
        Format::Version => is_version(value),
    }
}

fn hex(part: &str, length: usize) -> bool {
    part.len() == length && part.chars().all(|c| c.is_ascii_hexdigit())
}

/// A GUID in the `N`, `D`, `B` or `P` form; the `X` form, which starts with `{0x`, is taken as valid.
fn is_guid(value: &str) -> bool {
    let inner = match (value.chars().next(), value.chars().last()) {
        (Some('{'), Some('}')) | (Some('('), Some(')')) if value.len() > 2 => &value[1..value.len() - 1],
        _ => value,
    };
    if inner.starts_with("0x") {
        return true;
    }
    let parts: Vec<&str> = inner.split('-').collect();
    match parts.as_slice() {
        [whole] => hex(whole, GUID_DIGITS),
        groups @ [_, _, _, _, _] => groups.iter().zip(GUID_GROUP_DIGITS).all(|(group, digits)| hex(group, digits)),
        _ => false,
    }
}

/// A version of two to four numbers; a wildcard is taken as valid.
fn is_version(value: &str) -> bool {
    if value.contains('*') {
        return true;
    }
    let parts: Vec<&str> = value.split('.').collect();
    (MIN_VERSION_PARTS..=MAX_VERSION_PARTS).contains(&parts.len()) && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) && p.parse::<u32>().is_ok_and(|n| n <= i32::MAX as u32))
}

#[cfg(test)]
mod tests {
    use super::{is_guid, is_version};

    #[test]
    fn guids_and_versions_are_told_from_other_text() {
        for good in ["6f1f0c2e-3b0a-4d5e-9c11-0a1b2c3d4e5f", "6F1F0C2E3B0A4D5E9C110A1B2C3D4E5F", "{6f1f0c2e-3b0a-4d5e-9c11-0a1b2c3d4e5f}", "{0x1,0x2}"] {
            assert!(is_guid(good), "{good}");
        }
        for bad in ["not-a-guid", "6f1f0c2e-3b0a-4d5e-9c11", "6f1f0c2e-3b0a-4d5e-9c11-0a1b2c3d4e5g", "{6f1f0c2e-3b0a-4d5e-9c11-0a1b2c3d4e5f"] {
            assert!(!is_guid(bad), "{bad}");
        }
        for good in ["1.0", "1.2.3", "1.2.3.4", "1.0.*"] {
            assert!(is_version(good), "{good}");
        }
        for bad in ["1", "1.2.3.4.5", "1.x", "a.b", "1..2", "1.2.3-beta"] {
            assert!(!is_version(bad), "{bad}");
        }
    }
}
