//! The result type of the predefined operators on operands of known types, by the numeric
//! promotions of the C# specification (ECMA-334 section 12.4). An operand pair the predefined
//! operators do not accept, or one a user could overload, has no result here.

use ward_analysis_api::domain::types::TypeRef;

const SIGNED_SMALL: [&str; 3] = ["System.SByte", "System.Int16", "System.Int32"];
const UNSIGNED: [&str; 4] = ["System.Byte", "System.UInt16", "System.Char", "System.UInt32"];

fn name(ty: &TypeRef) -> Option<&str> {
    (ty.array_depth == 0 && ty.arguments.is_empty()).then_some(ty.name.as_str())
}

fn integral(name: &str) -> bool {
    [SIGNED_SMALL.as_slice(), UNSIGNED.as_slice(), &["System.Int64", "System.UInt64"]].concat().contains(&name)
}

fn numeric(name: &str) -> bool {
    integral(name) || ["System.Single", "System.Double", "System.Decimal"].contains(&name)
}

/// The keyword of the type both operands convert to for an arithmetic or bitwise operator.
fn promoted(left: &str, right: &str) -> Option<&'static str> {
    let has = |word: &str| left == word || right == word;
    let other = |word: &str| if left == word { right } else { left };
    if has("System.Decimal") {
        return (!["System.Single", "System.Double"].contains(&other("System.Decimal"))).then_some("decimal");
    }
    if has("System.Double") {
        return Some("double");
    }
    if has("System.Single") {
        return Some("float");
    }
    if has("System.UInt64") {
        let rest = other("System.UInt64");
        return (UNSIGNED.contains(&rest) || rest == "System.UInt64").then_some("ulong");
    }
    if has("System.Int64") {
        return Some("long");
    }
    if has("System.UInt32") {
        // A constant `int` converts to `uint`, so the type of `u + 1` depends on whether it is one.
        return (!SIGNED_SMALL.contains(&other("System.UInt32"))).then_some("uint");
    }
    Some("int")
}

/// The keyword of the type of `left op right`, for an operator that gives a new type.
pub(super) fn binary(op: &str, left: &TypeRef, right: &TypeRef) -> Option<&'static str> {
    let (l, r) = (name(left)?, name(right)?);
    match op {
        "+" if l == "System.String" || r == "System.String" => Some("string"),
        "+" | "-" | "*" | "/" | "%" if numeric(l) && numeric(r) => promoted(l, r),
        "&" | "|" | "^" if l == "System.Boolean" && r == "System.Boolean" => Some("bool"),
        "&" | "|" | "^" if integral(l) && integral(r) => promoted(l, r),
        "<<" | ">>" if integral(l) && SIGNED_SMALL.iter().chain(&["System.Byte", "System.UInt16", "System.Char"]).any(|ok| *ok == r) => shifted(l),
        "&&" | "||" if l == "System.Boolean" && r == "System.Boolean" => Some("bool"),
        "<" | ">" | "<=" | ">=" if numeric(l) && numeric(r) => Some("bool"),
        "==" | "!=" if builtin(l) && builtin(r) => Some("bool"),
        _ => None,
    }
}

fn shifted(left: &str) -> Option<&'static str> {
    match left {
        "System.UInt32" => Some("uint"),
        "System.Int64" => Some("long"),
        "System.UInt64" => Some("ulong"),
        _ => Some("int"),
    }
}

/// A type whose `==` is the predefined one.
fn builtin(name: &str) -> bool {
    numeric(name) || name == "System.Boolean" || name == "System.String"
}

/// The keyword of the type of `op operand`.
pub(super) fn unary(op: &str, operand: &TypeRef) -> Option<&'static str> {
    let ty = name(operand)?;
    match (op, ty) {
        ("!", "System.Boolean") => Some("bool"),
        ("+" | "-" | "~", "System.SByte" | "System.Byte" | "System.Int16" | "System.UInt16" | "System.Char" | "System.Int32") => Some("int"),
        ("+" | "~", "System.UInt32") => Some("uint"),
        ("+" | "-" | "~", "System.Int64") => Some("long"),
        ("+" | "~", "System.UInt64") => Some("ulong"),
        ("+" | "-", "System.Single") => Some("float"),
        ("+" | "-", "System.Double") => Some("double"),
        ("+" | "-", "System.Decimal") => Some("decimal"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ty(name: &str) -> TypeRef {
        TypeRef { name: format!("System.{name}"), arguments: Vec::new(), array_depth: 0, primitive: true }
    }

    #[test]
    fn arithmetic_promotes_to_the_wider_type_and_rejects_the_mixes_the_language_rejects() {
        let of = |op, l: &str, r: &str| binary(op, &ty(l), &ty(r));
        assert_eq!(of("+", "Int32", "Int32"), Some("int"));
        assert_eq!(of("+", "Byte", "Int16"), Some("int"));
        assert_eq!(of("*", "Int32", "Int64"), Some("long"));
        assert_eq!(of("-", "UInt32", "Int32"), None);
        assert_eq!(of("-", "UInt32", "Int64"), Some("long"));
        assert_eq!(of("-", "UInt32", "Char"), Some("uint"));
        assert_eq!(of("/", "UInt64", "Byte"), Some("ulong"));
        assert_eq!(of("/", "UInt64", "Int32"), None);
        assert_eq!(of("+", "Int32", "Double"), Some("double"));
        assert_eq!(of("+", "Single", "Int64"), Some("float"));
        assert_eq!(of("+", "Decimal", "Int32"), Some("decimal"));
        assert_eq!(of("+", "Decimal", "Double"), None);
        assert_eq!(of("+", "Boolean", "Int32"), None);
    }

    #[test]
    fn strings_comparisons_logic_bits_and_shifts_have_their_own_results() {
        let of = |op, l: &str, r: &str| binary(op, &ty(l), &ty(r));
        assert_eq!(of("+", "String", "Int32"), Some("string"));
        assert_eq!(of("+", "Object", "String"), Some("string"));
        assert_eq!(of("==", "String", "String"), Some("bool"));
        assert_eq!(of("==", "String", "Int32"), Some("bool"));
        assert_eq!(of("==", "Object", "Object"), None);
        assert_eq!(of("<", "Int32", "Double"), Some("bool"));
        assert_eq!(of("<", "String", "String"), None);
        assert_eq!(of("&&", "Boolean", "Boolean"), Some("bool"));
        assert_eq!(of("&&", "Boolean", "Int32"), None);
        assert_eq!(of("|", "Boolean", "Boolean"), Some("bool"));
        assert_eq!(of("&", "Int32", "UInt32"), None);
        assert_eq!(of("&", "Double", "Int32"), None);
        assert_eq!(of("<<", "UInt32", "Int32"), Some("uint"));
        assert_eq!(of("<<", "Byte", "Int32"), Some("int"));
        assert_eq!(of("<<", "Int32", "Int64"), None);
        let array = TypeRef { array_depth: 1, ..ty("Int32") };
        assert_eq!(binary("+", &array, &ty("Int32")), None);
    }

    #[test]
    fn unary_operators_promote_and_negating_an_unsigned_is_not_read() {
        let of = |op, t: &str| unary(op, &ty(t));
        assert_eq!(of("-", "Byte"), Some("int"));
        assert_eq!(of("-", "Int64"), Some("long"));
        assert_eq!(of("-", "UInt32"), None);
        assert_eq!(of("~", "UInt64"), Some("ulong"));
        assert_eq!(of("~", "Double"), None);
        assert_eq!(of("!", "Boolean"), Some("bool"));
        assert_eq!(of("!", "Int32"), None);
        assert_eq!(of("-", "Double"), Some("double"));
    }
}
