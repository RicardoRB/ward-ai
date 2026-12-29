//! The functions and modules a `serde` attribute names in a string, which the semantic model does
//! not read as uses: `#[serde(default = "default_port")]` calls `default_port`, and
//! `#[serde(with = "wire")]` calls `wire::serialize` and `wire::deserialize`.
use super::usage::captured_names;
use ra_ap_syntax::{NodeOrToken, SyntaxKind, SyntaxNode};

/// The tokens of one `key = "literal"` pair of a serde attribute.
const KEY_EQUALS_LITERAL: usize = 3;

/// The keys of a `serde` attribute whose string is a path to a function or, for `with`, a module.
const KEYS: [&str; 10] = [
    "default",
    "deserialize_with",
    "serialize_with",
    "skip_serializing_if",
    "with",
    "getter",
    "from",
    "into",
    "try_from",
    "remote",
];

/// The names the strings of `attribute` use: those that a format string captures (`"{MSG}"`), as
/// the derive of an error reads it, in every attribute but `doc`; and, when the attribute holds
/// `serde`, those of the functions and modules it calls, one for each segment of a path
/// (`crate::util::default_port` gives `crate`, `util` and `default_port`).
pub(super) fn of(attribute: &SyntaxNode) -> Vec<String> {
    let tokens: Vec<_> = attribute
        .descendants_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .filter(|token| !token.kind().is_trivia())
        .collect();
    let mut names = Vec::new();
    if tokens.iter().find(|token| token.kind() == SyntaxKind::IDENT).is_none_or(|name| name.text() != "doc") {
        names.extend(tokens.iter().filter(|token| token.kind() == SyntaxKind::STRING).flat_map(|token| captured_names(token.text())));
    }
    if !tokens.iter().any(|token| token.kind() == SyntaxKind::IDENT && token.text() == "serde") {
        return names;
    }
    for window in tokens.windows(KEY_EQUALS_LITERAL) {
        let [key, equals, literal] = window else { continue };
        if key.kind() == SyntaxKind::IDENT && KEYS.contains(&key.text()) && equals.kind() == SyntaxKind::EQ && literal.kind() == SyntaxKind::STRING {
            names.extend(segments(literal.text()));
            if key.text() == "with" {
                names.extend(["serialize".to_owned(), "deserialize".to_owned()]);
            }
        }
    }
    names
}

/// The identifiers of the text of a string literal, without its quotes.
fn segments(literal: &str) -> impl Iterator<Item = String> + '_ {
    literal
        .trim_start_matches(['r', '#'])
        .trim_end_matches('#')
        .trim_matches('"')
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|segment| !segment.is_empty())
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ra_ap_syntax::{AstNode, Edition, SourceFile, ast};

    fn names(attribute: &str) -> Vec<String> {
        let text = format!("{attribute}\nstruct S;\n");
        let tree = SourceFile::parse(&text, Edition::CURRENT).tree();
        let attr = tree.syntax().descendants().find_map(ast::Attr::cast).expect("an attribute");
        of(attr.syntax())
    }

    #[test]
    fn a_serde_path_gives_every_segment_and_with_gives_the_module_functions() {
        assert_eq!(names("#[serde(default = \"crate::util::default_port\", skip_serializing_if = \"is_zero\")]"), ["crate", "util", "default_port", "is_zero"]);
        assert_eq!(names("#[serde(with = \"wire\")]"), ["wire", "serialize", "deserialize"]);
        assert_eq!(names("#[cfg_attr(feature = \"x\", serde(deserialize_with = r#\"self::parse\"#))]"), ["self", "parse"]);
    }

    #[test]
    fn a_string_that_names_nothing_or_an_attribute_of_another_crate_gives_nothing() {
        assert!(names("#[serde(rename = \"type\")]").is_empty());
        assert!(names("#[doc(default = \"helper\")]").is_empty());
    }
}
