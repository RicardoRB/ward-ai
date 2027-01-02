//! `operator-overload-without-named-alternate`: a public operator of an externally visible class
//! or struct has no public or protected method with the name that languages without operator
//! overloading use for it (`Add` for `+`, `ToInt32` or `FromInt32` for a conversion to or from
//! `int`, ...), in the type or in what it inherits. An inherited method counts only when the
//! members of every ancestor are known.

use super::tree::{Member, TypeDecl, class_and_struct_declarations};
use crate::domain::syntax::{child, children, name_text, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{Accessibility, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("operator-overload-without-named-alternate", (&["class_declaration", "struct_declaration"], &[FactKind::Members], find)),
];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    for decl in class_and_struct_declarations(root).iter().filter(|d| d.externally_visible) {
        for member in decl.members.iter().filter(|m| m.body.kind == "operator_declaration" && m.mods.contains("public")) {
            let Some(names) = alternates(member.body) else { continue };
            if !names.iter().any(|name| declares(decl, name)) && !inherits(decl, types, &names) {
                found.push(member.body.span);
            }
        }
    }
    found
}

fn visible(member: &Member<'_>) -> bool {
    member.mods.contains("public") || member.mods.contains("protected")
}

fn declares(decl: &TypeDecl<'_>, name: &str) -> bool {
    decl.members.iter().any(|m| m.body.kind == "method_declaration" && visible(m) && name_text_of(m.body) == name)
}

fn name_text_of(method: &SyntaxNode) -> String {
    child(method, "member_name").map(name_text).unwrap_or_default()
}

/// Whether a visible method of an ancestor has one of the names; true when the ancestors are not all known.
fn inherits(decl: &TypeDecl<'_>, types: &UnitTypeFacts, names: &[String]) -> bool {
    let Some(members) = types.members_of(&decl.node.span).filter(|m| m.unresolved_methods == 0) else { return true };
    members
        .inherited_methods
        .iter()
        .any(|m| names.contains(&m.name) && matches!(m.accessibility, Some(Accessibility::Public | Accessibility::Protected | Accessibility::ProtectedInternal)))
}

/// The names of the alternative methods of an operator, or none for an operator the rule leaves out.
fn alternates(operator: &SyntaxNode) -> Option<Vec<String>> {
    let parameters = child(operator, "parameter_list").map_or(0, |list| children(list, "parameter").count());
    if operator.children.iter().any(|c| matches!(text(c).as_str(), "implicit" | "explicit")) {
        return conversion(operator);
    }
    let token = text(child(operator, "overloadable_operator")?);
    let find = |table: &[(&str, &'static [&'static str])]| table.iter().find(|(op, _)| *op == token).map(|(_, names)| *names);
    let names = if parameters == 1 { find(UNARY).or_else(|| find(OPERATORS)) } else { find(OPERATORS) }?;
    Some(names.iter().map(|n| (*n).to_owned()).collect())
}

/// The alternative names of the unary forms of an operator that is also binary.
const UNARY: &[(&str, &[&str])] = &[("+", &["Plus"]), ("-", &["Negate"])];

/// The alternative names of each operator the rule covers.
const OPERATORS: &[(&str, &[&str])] = &[
    ("+", &["Add"]),
    ("-", &["Subtract"]),
    ("++", &["Increment"]),
    ("--", &["Decrement"]),
    ("!", &["LogicalNot"]),
    ("~", &["OnesComplement"]),
    ("*", &["Multiply"]),
    ("/", &["Divide"]),
    ("%", &["Mod", "Remainder"]),
    ("&", &["BitwiseAnd"]),
    ("|", &["BitwiseOr"]),
    ("^", &["Xor"]),
    ("<<", &["LeftShift"]),
    (">>", &["RightShift"]),
    ("==", &["Equals"]),
    ("!=", &["Equals"]),
    (">", &["CompareTo", "Compare"]),
    (">=", &["CompareTo", "Compare"]),
    ("<", &["CompareTo", "Compare"]),
    ("<=", &["CompareTo", "Compare"]),
];

/// `To<Target>` and `From<Source>` of a conversion operator.
fn conversion(operator: &SyntaxNode) -> Option<Vec<String>> {
    let target = type_name(child(operator, "type_")?)?;
    let source = type_name(child(child(child(operator, "parameter_list")?, "parameter")?, "type_")?)?;
    Some(vec![format!("To{target}"), format!("From{source}")])
}

/// The name a method uses for a type: the .NET name of a keyword type, the last name of a simple one.
fn type_name(node: &SyntaxNode) -> Option<String> {
    let written = text(node);
    let keyword = [
        ("int", "Int32"),
        ("uint", "UInt32"),
        ("long", "Int64"),
        ("ulong", "UInt64"),
        ("short", "Int16"),
        ("ushort", "UInt16"),
        ("byte", "Byte"),
        ("sbyte", "SByte"),
        ("bool", "Boolean"),
        ("char", "Char"),
        ("float", "Single"),
        ("double", "Double"),
        ("decimal", "Decimal"),
        ("string", "String"),
        ("object", "Object"),
    ]
    .iter()
    .find(|(word, _)| *word == written);
    if let Some((_, name)) = keyword {
        return Some((*name).to_owned());
    }
    let plain = written.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.');
    plain.then(|| written.rsplit('.').next().unwrap_or(&written).to_owned())
}
