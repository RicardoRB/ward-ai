//! JSON with comments and trailing commas, as `tsconfig` files and other tool configs are written.
use super::manifest::NodeManifest;

/// `text` as a manifest, once its comments and trailing commas are dropped.
#[must_use]
pub fn parse(text: &str) -> Option<NodeManifest> {
    NodeManifest::parse(&without_trailing_commas(&without_comments(text)))
}

/// `text` without its `//` and `/* */` comments; a string keeps what looks like one.
fn without_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(current) = rest.chars().next() {
        if current == '"' {
            rest = copy_string(rest, &mut out);
        } else if rest.starts_with("//") {
            rest = rest.find('\n').map_or("", |end| &rest[end..]);
        } else if let Some(after) = rest.strip_prefix("/*") {
            rest = after.find("*/").map_or("", |end| &after[end + 2..]);
        } else {
            out.push(current);
            rest = &rest[current.len_utf8()..];
        }
    }
    out
}

fn copy_string<'t>(text: &'t str, out: &mut String) -> &'t str {
    let mut chars = text.char_indices();
    let mut end = text.len();
    if let Some((_, quote)) = chars.next() {
        out.push(quote);
    }
    while let Some((at, current)) = chars.next() {
        out.push(current);
        if current == '\\' {
            if let Some((_, escaped)) = chars.next() {
                out.push(escaped);
            }
        } else if current == '"' {
            end = at + 1;
            break;
        }
    }
    &text[end..]
}

/// `text` with every comma that only whitespace separates from a closing brace or bracket
/// dropped, as the pattern `,(\s*[}\]])` of 0.12.x replaces it.
fn without_trailing_commas(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for (at, current) in text.char_indices() {
        let closes = text[at + current.len_utf8()..]
            .trim_start()
            .starts_with(['}', ']']);
        if current != ',' || !closes {
            out.push(current);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{without_comments, without_trailing_commas};

    #[test]
    fn a_string_keeps_comment_marks() {
        assert_eq!(without_comments("{\"a\": \"//x\\\"/*\"} // c"), "{\"a\": \"//x\\\"/*\"} ");
    }

    #[test]
    fn a_multibyte_character_before_a_comma_does_not_split_the_text() {
        assert_eq!(without_trailing_commas("{\"a\": \"ä\",\n}"), "{\"a\": \"ä\"\n}");
    }
}
