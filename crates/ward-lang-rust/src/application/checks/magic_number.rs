//! `rust-magic-number`: a numeric literal written in an expression, where a named constant would say what it is.
//!
//! The syntax tree decides what is a magic number, never the text around it: a number inside a string or a comment is
//! no literal node. A literal is left alone where the language already names it or where it is not a value of the
//! program: the initializer of a `const`, a `static` or an enum discriminant, an attribute, an array length, a
//! macro argument the parser leaves as tokens, a `let` that binds the literal to a name, and test code (a `#[test]`
//! function, a `#[cfg(test)]` item, a file under `tests`, `benches` or `examples`, a file named `tests.rs`). The
//! values 0, 1, 2, 10, 100 and 1000 are never reported, whatever their base, suffix or separators. Bit work is not
//! counting either: a hexadecimal, octal or binary literal states a bit layout, and an operand of a shift or of
//! `&`, `|` and `^` is a width or a mask, and so is a bit width (8, 16, 32, 63, 64, 127, 128) in arithmetic
//! (`64 - x.leading_zeros()`, `byte % 64`, `size * 8`); the same numbers as a limit, a capacity or a loop bound are
//! still reported. The length argument of a serializer call (`serialize_struct("X", 3)`, `serialize_seq(Some(3))`) is
//! the count of the fields or items written next, and is not reported either. The position in an index (`parts[3]`) is where an element sits, not a quantity.
use crate::domain::trees::{child, children, text};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

/// The children of an arithmetic operation: the left operand, the operator and the right operand.
const BINARY_OPERATION_PARTS: usize = 3;

/// The radix of hexadecimal and of octal literals.
const HEX_RADIX: u32 = 16;
const OCTAL_RADIX: u32 = 8;

/// The checks of this module, by name.
pub fn checks() -> BTreeMap<String, CheckFactory> {
    BTreeMap::from([(
        "rust-magic-number".to_owned(),
        CheckFactory::new(|body: &RuleBody| Ok(BuiltCheck::Unit(Box::new(MagicNumber { message: body.required("message")? })))),
    )])
}

/// The values every program uses without a name.
const COMMON: [u128; 6] = [0, 1, 2, 10, 100, 1000];

/// The same values as floats.
const COMMON_FLOATS: [f64; 6] = [0.0, 1.0, 2.0, 10.0, 100.0, 1000.0];

/// The directories of a package whose files are test code.
const TEST_DIRECTORIES: [&str; 3] = ["tests", "benches", "examples"];

/// The bit widths of the integer types and their largest bit index, which arithmetic on bits uses.
const WIDTHS: [u128; 7] = [8, 16, 32, 63, 64, 127, 128];

/// The methods of a serializer that take the number of the fields or items that follow.
const SERIALIZER_METHODS: [&str; 7] =
    ["serialize_struct", "serialize_struct_variant", "serialize_tuple", "serialize_tuple_struct", "serialize_tuple_variant", "serialize_seq", "serialize_map"];

/// The attribute names that make a function a test.
const TEST_ATTRIBUTES: [&str; 4] = ["test", "rstest", "test_case", "bench"];

struct MagicNumber {
    message: String,
}

impl RuleCheck for MagicNumber {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let path = unit.path().replace('\\', "/");
        if is_test_path(&path) {
            return Vec::new();
        }
        let mut found = Vec::new();
        visit(root, &mut Vec::new(), &mut found);
        found.into_iter().map(|literal| RuleMatch::at(literal.span, self.message.replace("{value}", &text(literal)))).collect()
    }
}

/// Whether the file holds test code by its path: a test directory, or the `tests.rs` of a `#[cfg(test)] mod tests;`.
fn is_test_path(path: &str) -> bool {
    path.split('/').any(|part| TEST_DIRECTORIES.contains(&part) || part == "tests.rs")
}

fn visit<'a>(node: &'a SyntaxNode, ancestors: &mut Vec<&'a SyntaxNode>, found: &mut Vec<&'a SyntaxNode>) {
    match node.kind.as_str() {
        "constantItem" | "staticItem" | "enumItemDiscriminant" | "outerAttribute" | "innerAttribute" | "tokenTree" | "delimTokenTree" => {}
        "item" | "associatedItem" if is_test_item(node) => {}
        "literalExpression" => report(node, ancestors, found),
        _ => {
            ancestors.push(node);
            for part in measured_children(node) {
                visit(part, ancestors, found);
            }
            ancestors.pop();
        }
    }
}

/// The children of `node` that hold program values: an array type's length and an array repeat's count are sizes of
/// a type, not values.
fn measured_children(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    match node.kind.as_str() {
        "arrayType" => children(node, "type_").collect(),
        "arrayElements" if node.children.iter().any(|part| part.kind == "';'") => node.children.iter().take(1).collect(),
        _ => node.children.iter().collect(),
    }
}

fn report<'a>(literal: &'a SyntaxNode, ancestors: &[&SyntaxNode], found: &mut Vec<&'a SyntaxNode>) {
    let numeric = literal.children.iter().any(|part| matches!(part.kind.as_str(), "INTEGER_LITERAL" | "FLOAT_LITERAL"));
    if numeric && !is_common(&text(literal)) && !is_bit_pattern(&text(literal)) && !is_named_by_let(ancestors) && !is_bit_operand(ancestors) && !is_width_arithmetic(&text(literal), ancestors) && !is_index(ancestors) && !is_serializer_length(ancestors) {
        found.push(literal);
    }
}

/// Whether the literal is written in base 16, 8 or 2.
fn is_bit_pattern(spelling: &str) -> bool {
    matches!(spelling.get(..2), Some("0x" | "0X" | "0o" | "0O" | "0b" | "0B"))
}

/// Whether the literal is an operand of a shift or of a bitwise `&`, `|` or `^`, possibly in the compound assignment.
fn is_bit_operand(ancestors: &[&SyntaxNode]) -> bool {
    let operation = ancestors.iter().rev().find(|ancestor| !(ancestor.kind == "expression" && is_wrapper(ancestor)));
    operation.is_some_and(|operation| operation.children.iter().any(is_bit_operator))
}

/// Whether the literal is an argument of a serializer method, directly or inside `Some(..)`.
fn is_serializer_length(ancestors: &[&SyntaxNode]) -> bool {
    let mut end = ancestors.len();
    loop {
        while end > 0 && ancestors[end - 1].kind == "expression" && is_wrapper(ancestors[end - 1]) {
            end -= 1;
        }
        if end < 2 || ancestors[end - 1].kind != "callParams" {
            return false;
        }
        let call = ancestors[end - 2];
        if is_serializer_call(call) {
            return true;
        }
        if !is_some_call(call) {
            return false;
        }
        end -= 2;
    }
}

/// A method call `receiver.name(..)` whose name is one of `SERIALIZER_METHODS`.
fn is_serializer_call(call: &SyntaxNode) -> bool {
    children(call, "pathExprSegment").any(|segment| SERIALIZER_METHODS.contains(&text(segment).as_str()))
        && call.children.iter().any(|part| part.kind == "'.'")
}

/// A call `Some(..)`.
fn is_some_call(call: &SyntaxNode) -> bool {
    call.children.first().is_some_and(|callee| text(callee) == "Some") && call.children.iter().any(|part| part.kind == "callParams")
}

/// Whether the literal is the whole index of `receiver[index]`.
fn is_index(ancestors: &[&SyntaxNode]) -> bool {
    let operation = ancestors.iter().rev().find(|ancestor| !(ancestor.kind == "expression" && is_wrapper(ancestor)));
    operation.is_some_and(|operation| matches!(operation.children.as_slice(), [_, open, _, close] if open.kind == "'['" && close.kind == "']'"))
}

/// Whether the literal is a bit width written as an operand of `+`, `-`, `*`, `/` or `%`.
fn is_width_arithmetic(spelling: &str, ancestors: &[&SyntaxNode]) -> bool {
    let clean: String = spelling.chars().filter(|c| *c != '_').collect();
    let width = integer(&clean).is_some_and(|number| WIDTHS.contains(&number));
    let operation = ancestors.iter().rev().find(|ancestor| !(ancestor.kind == "expression" && is_wrapper(ancestor)));
    width && operation.is_some_and(|operation| operation.children.iter().any(|part| matches!(part.kind.as_str(), "'+'" | "'-'" | "'*'" | "'/'" | "'%'") && operation.children.len() == BINARY_OPERATION_PARTS))
}

fn is_bit_operator(node: &SyntaxNode) -> bool {
    match node.kind.as_str() {
        "shl" | "shr" | "'&'" | "'|'" | "'^'" => true,
        "compoundAssignOperator" => matches!(text(node).as_str(), "<<=" | ">>=" | "&=" | "|=" | "^="),
        _ => false,
    }
}

/// Whether the literal is the whole initializer of a `let`, optionally negated: the binding gives it its name.
fn is_named_by_let(ancestors: &[&SyntaxNode]) -> bool {
    let mut parents = ancestors.iter().rev();
    let mut current = parents.next();
    while current.is_some_and(|parent| parent.kind == "expression" && is_wrapper(parent)) {
        current = parents.next();
    }
    current.is_some_and(|parent| parent.kind == "letStatement")
}

/// An `expression` that only wraps its operand or negates it.
fn is_wrapper(node: &SyntaxNode) -> bool {
    match node.children.as_slice() {
        [_] => true,
        [sign, _] => sign.kind == "'-'",
        _ => false,
    }
}

fn is_test_item(item: &SyntaxNode) -> bool {
    children(item, "outerAttribute").any(is_test_attribute)
}

fn is_test_attribute(attribute: &SyntaxNode) -> bool {
    let Some(attr) = child(attribute, "attr") else { return false };
    let Some(path) = child(attr, "simplePath") else { return false };
    let segments: Vec<String> = children(path, "simplePathSegment").map(text).collect();
    match (segments.last().map(String::as_str), child(attr, "attrInput")) {
        (Some(last), None) => TEST_ATTRIBUTES.contains(&last),
        (Some("cfg"), Some(input)) => {
            let names = identifiers(input);
            names.iter().any(|name| name == "test") && !names.windows(2).any(|pair| pair[0] == "not" && pair[1] == "test")
        }
        _ => false,
    }
}

fn identifiers(node: &SyntaxNode) -> Vec<String> {
    let mut names = Vec::new();
    collect_identifiers(node, &mut names);
    names
}

fn collect_identifiers(node: &SyntaxNode, names: &mut Vec<String>) {
    if node.kind == "identifier" {
        names.push(text(node));
    }
    node.children.iter().for_each(|part| collect_identifiers(part, names));
}

/// Whether the literal spells one of the common values.
fn is_common(spelling: &str) -> bool {
    let clean: String = spelling.chars().filter(|c| *c != '_').collect();
    match integer(&clean) {
        Some(number) => COMMON.contains(&number),
        None => {
            let end = clean.find(['u', 'i', 'f']).unwrap_or(clean.len());
            clean[..end].parse::<f64>().is_ok_and(|number| COMMON_FLOATS.contains(&number))
        }
    }
}

/// The value of an integer literal without its suffix, in any base; `None` for a float or a literal too large.
fn integer(clean: &str) -> Option<u128> {
    let (radix, digits) = match clean.get(..2) {
        Some("0x" | "0X") => (HEX_RADIX, &clean[2..]),
        Some("0o" | "0O") => (OCTAL_RADIX, &clean[2..]),
        Some("0b" | "0B") => (2, &clean[2..]),
        _ => (10, clean),
    };
    let end = digits.find(['u', 'i']).unwrap_or(digits.len());
    u128::from_str_radix(&digits[..end], radix).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::AnalysisLanguage;
    use ward_analysis_api::domain::port::LanguageFrontend;
    use ward_frontend::infrastructure::rust::RustFrontend;

    fn reported(path: &str, source: &str) -> Vec<String> {
        let unit = SourceUnit::new(path, AnalysisLanguage::Rust, source).unwrap();
        let tree = RustFrontend.parse(&unit).tree;
        MagicNumber { message: "{value}".to_owned() }.matches(&tree, &unit).into_iter().map(|found| found.message).collect()
    }

    #[test]
    fn the_common_values_are_never_magic_in_any_spelling() {
        for spelling in ["0", "1", "2", "10", "100", "1000", "1_000", "100u32", "0x0", "0b1", "0o2", "1000usize", "2.0", "0.0", "1e3", "1000f64", "10_f32"] {
            assert!(is_common(spelling), "{spelling}");
        }
    }

    #[test]
    fn other_values_are_magic_in_any_spelling() {
        for spelling in ["3", "7", "255", "0xff", "0b11", "1_001", "2.5", "0.75", "1e4", "86400u64"] {
            assert!(!is_common(spelling), "{spelling}");
        }
    }

    #[test]
    fn a_number_in_a_string_or_a_comment_is_not_a_literal() {
        assert!(reported("src/lib.rs", "fn f() -> &'static str {\n    // 4096\n    \"4096\"\n}\n").is_empty());
    }

    #[test]
    fn a_number_in_an_expression_is_reported_with_its_spelling() {
        assert_eq!(reported("src/lib.rs", "fn f(x: u32) -> u32 {\n    x + 4_096u32\n}\n"), ["4_096u32"]);
    }

    #[test]
    fn a_let_names_its_literal_but_not_a_literal_inside_a_larger_initializer() {
        assert!(reported("src/lib.rs", "fn f() {\n    let size = -7;\n}\n").is_empty());
        assert_eq!(reported("src/lib.rs", "fn f(x: u32) {\n    let size = x + 7;\n}\n"), ["7"]);
    }

    #[test]
    fn constants_discriminants_attributes_and_array_lengths_are_not_magic() {
        let source = "const A: u32 = 5 * 6;\nstatic B: u32 = 7;\nenum E { X = 9 }\n#[repr(align(64))]\nstruct S;\nfn f() -> [u8; 33] {\n    [0; 33]\n}\n";
        assert!(reported("src/lib.rs", source).is_empty());
    }

    #[test]
    fn bit_patterns_and_the_operands_of_shifts_and_masks_are_not_magic() {
        let source = "fn f(x: u32) -> u32 {\n    let mut y = (x >> 24) & 255 | 0xF0;\n    y <<= 3;\n    y ^= 7;\n    y\n}\n";
        assert!(reported("src/lib.rs", source).is_empty());
        assert_eq!(reported("src/lib.rs", "fn f(x: u32) -> u32 {\n    x * 24 + (x >> 24)\n}\n"), ["24"]);
    }

    #[test]
    fn a_bit_width_in_arithmetic_is_not_magic_but_as_a_limit_it_is() {
        let source = "fn f(x: u64, n: u32) -> u64 {\n    let a = 64 - n;\n    x % 64 + n as u64 * 8\n}\n";
        assert!(reported("src/lib.rs", source).is_empty());
        assert_eq!(reported("src/lib.rs", "fn f(n: u32) -> bool {\n    n <= 64\n}\n"), ["64"]);
        assert_eq!(reported("src/lib.rs", "fn f() -> Vec<u8> {\n    Vec::with_capacity(32)\n}\n"), ["32"]);
    }

    #[test]
    fn the_position_in_an_index_is_not_magic_but_a_range_bound_is() {
        assert!(reported("src/lib.rs", "fn f(p: &[u8]) -> u8 {\n    p[7]\n}\n").is_empty());
        assert_eq!(reported("src/lib.rs", "fn f(p: &[u8]) -> &[u8] {\n    &p[7..]\n}\n"), ["7"]);
    }

    #[test]
    fn the_length_argument_of_a_serializer_call_is_not_magic_but_another_method_is() {
        let source = "fn f<S>(s: S) {\n    s.serialize_struct(\"A\", 5);\n    s.serialize_seq(Some(3));\n    s.serialize_map(None);\n}\n";
        assert!(reported("src/lib.rs", source).is_empty());
        assert_eq!(reported("src/lib.rs", "fn f<S>(s: S) {\n    s.serialize_items(5);\n    s.push(Some(4));\n}\n"), ["5", "4"]);
    }

    #[test]
    fn the_repeated_value_of_an_array_is_still_checked() {
        assert_eq!(reported("src/lib.rs", "fn f() -> [u8; 33] {\n    [7; 33]\n}\n"), ["7"]);
    }

    #[test]
    fn test_functions_test_modules_and_test_directories_are_exempt() {
        let source = "#[test]\nfn a() {\n    f(5);\n}\n#[cfg(test)]\nmod tests {\n    fn b() {\n        f(6);\n    }\n}\n";
        assert!(reported("src/lib.rs", source).is_empty());
        assert!(reported("crates/x/tests/a.rs", "fn f() {\n    g(5);\n}\n").is_empty());
        assert!(reported("crates/x/src/tests.rs", "fn f() {\n    g(5);\n}\n").is_empty());
        assert!(reported("crates/x/examples/a.rs", "fn f() {\n    g(5);\n}\n").is_empty());
        assert_eq!(reported("src/lib.rs", "#[cfg(not(test))]\nfn c() {\n    f(5);\n}\n"), ["5"]);
        assert!(reported("src/lib.rs", "#[cfg(all(test, not(loom)))]\nfn d() {\n    f(5);\n}\n").is_empty());
    }
}
