//! The text with what is no code overwritten by spaces, which a [`super::view::View`] is made
//! with.

use crate::infrastructure::typescript::flow::kind::Kind;
use crate::infrastructure::typescript::flow::lexer::Raw;

/// `text` with the contents of its comments, strings, regexes and JSX text overwritten by spaces,
/// line breaks kept. `raws` are the tokens of `lexed`, and `bytes` holds the byte of each of its
/// characters.
pub(super) fn blanked(text: &str, lexed: &[char], bytes: &[usize], raws: &[Raw]) -> String {
    let mut out = text.to_owned().into_bytes();
    for raw in raws {
        let inner = match raw.kind {
            Kind::MultiLineComment | Kind::SingleLineComment | Kind::HtmlComment | Kind::CDataComment
            | Kind::TemplateStringAtom | Kind::TemplateStringEscapeAtom | Kind::JsxText => 0..0,
            Kind::StringLiteral | Kind::JsxStringLiteral => 1..1,
            Kind::RegularExpressionLiteral => {
                let closing = flags(lexed, raw) + 1;
                1..closing
            }
            _ => continue,
        };
        let start = raw.start + inner.start;
        let end = raw.stop.saturating_sub(inner.end).max(start);
        out[bytes[start]..bytes[end]].iter_mut().filter(|b| !matches!(b, b'\n' | b'\r')).for_each(|b| *b = b' ');
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
}

/// The number of characters of the flags of a regular expression.
fn flags(lexed: &[char], regex: &Raw) -> usize {
    let body = &lexed[regex.start..regex.stop];
    body.iter().rev().take_while(|&&c| c != '/').count()
}
