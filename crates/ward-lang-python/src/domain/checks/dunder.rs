//! Special methods that must return a value of one type.
use super::bodies::SCOPES;
use super::helpers::of_kinds;
use super::support::{FindBoxed, Hit, Pattern, java_pattern};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Literal {
    None,
    Bool,
    Int,
    Float,
    Str,
    Bytes,
    List,
    Tuple,
    Dict,
    Set,
    Unknown,
}

fn parse_expected(name: &str) -> Option<Literal> {
    Some(match name {
        "none" => Literal::None,
        "bool" => Literal::Bool,
        "int" => Literal::Int,
        "float" => Literal::Float,
        "str" => Literal::Str,
        "bytes" => Literal::Bytes,
        "list" => Literal::List,
        "tuple" => Literal::Tuple,
        "dict" => Literal::Dict,
        "set" => Literal::Set,
        _ => return None,
    })
}

static INT: Pattern =
    Pattern::new(|| java_pattern("[+-]?(0[xX][0-9a-fA-F_]+|0[oO][0-7_]+|0[bB][01_]+|\\d[\\d_]*)"));
static FLOAT: Pattern = Pattern::new(|| {
    java_pattern(
        "[+-]?(\\d[\\d_]*\\.[\\d_]*|\\.\\d[\\d_]*)([eE][+-]?\\d+)?|[+-]?\\d[\\d_]*[eE][+-]?\\d+",
    )
});

fn classify(value: &str) -> Literal {
    if value.is_empty() || value == "None" {
        Literal::None
    } else if value == "True" || value == "False" {
        Literal::Bool
    } else if INT.is_whole_match(value) {
        Literal::Int
    } else if FLOAT.is_whole_match(value) {
        Literal::Float
    } else {
        classify_quoted(value)
    }
}

fn classify_quoted(value: &str) -> Literal {
    let Some(quote) = value.find(['\'', '"']) else {
        return classify_bracketed(value);
    };
    let prefix = value[..quote].to_lowercase();
    if !prefix.chars().all(|c| "rbuf".contains(c)) {
        Literal::Unknown
    } else if prefix.contains('b') {
        Literal::Bytes
    } else {
        Literal::Str
    }
}

fn classify_bracketed(value: &str) -> Literal {
    match value.chars().next() {
        Some('[') => Literal::List,
        Some('{') if value.contains(':') || value == "{}" => Literal::Dict,
        Some('{') => Literal::Set,
        Some('(') => Literal::Tuple,
        _ => Literal::Unknown,
    }
}

fn method_name(function: &SyntaxNode) -> String {
    function
        .children
        .windows(2)
        .find(|pair| text(&pair[0]) == "def")
        .map(|pair| text(&pair[1]))
        .unwrap_or_default()
}

fn returned_text(statement: &SyntaxNode) -> String {
    let source = text(statement);
    let trimmed = source.trim();
    trimmed
        .strip_prefix("return")
        .map_or(trimmed, str::trim)
        .to_owned()
}

fn violates(value: &str, expected: Literal, non_negative: bool) -> bool {
    let actual = classify(value);
    if actual == Literal::Unknown {
        return false;
    }
    let negative = non_negative
        && expected == Literal::Int
        && actual == Literal::Int
        && value.starts_with('-');
    negative || (actual != expected && !(expected == Literal::Int && actual == Literal::Bool))
}

/// A `return` in `method` whose literal value is not of the `expected` type, or `None` when the
/// name of the type is unknown.
#[must_use]
pub fn dunder_return(method: String, expected: &str, non_negative: bool) -> Option<FindBoxed> {
    let expected = parse_expected(expected)?;
    Some(Box::new(move |root, _| {
        let mut found = Vec::new();
        for scope in of_kinds(root, &["funcdef"]) {
            if method_name(scope.node) != method {
                continue;
            }
            for ret in visits(scope.node, &|k| k == "return_stmt") {
                let nested = ret.ancestors.iter().skip(1).any(|a| {
                    SCOPES.contains(&a.kind.as_str())
                        || matches!(a.kind.as_str(), "async_funcdef" | "lambdef")
                });
                if !nested && violates(&returned_text(ret.node), expected, non_negative) {
                    found.push(Hit::at(ret.node.span));
                }
            }
        }
        found
    }))
}
