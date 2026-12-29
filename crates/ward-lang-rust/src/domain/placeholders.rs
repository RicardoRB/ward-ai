//! The `{..}` placeholders of the format string of a Rust formatting macro, read from the literal as
//! it is written (the `std::fmt` documentation gives the syntax).

/// The argument that a placeholder, or a width or precision ending in `$`, names.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Named {
    /// None: the next argument in order.
    Next,
    Index(usize),
    /// A named argument or a captured variable, whose name starts at the `at`th character of the content.
    Name { name: String, at: usize },
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Placeholder {
    pub(crate) value: Named,
    /// The arguments that its width and precision are read from.
    pub(crate) counts: Vec<Named>,
    /// Whether `.*` takes the next argument as the precision, before the value.
    pub(crate) star: bool,
    /// Whether the value is written with `Debug`.
    pub(crate) debug: bool,
}

const ALIGNMENTS: [char; 3] = ['<', '^', '>'];
/// The first character that an escape can give without it being part of the syntax of placeholders.
const BEYOND_ASCII: u32 = 0x80;
/// What comes before the digits of a `\u{..}` escape.
const UNICODE_OPENING: &str = "\\u{";
const HEX_RADIX: u32 = 16;

/// The placeholders of `content`, the characters between the quotes of a literal (`raw` for a raw
/// string); `None` when one cannot be read, or an escape may stand for a character of the syntax.
pub(crate) fn placeholders(content: &[char], raw: bool) -> Option<Vec<Placeholder>> {
    let mut found = Vec::new();
    let mut at = 0;
    while at < content.len() {
        let next = content.get(at + 1).copied();
        match content[at] {
            '\\' if !raw => at = escape_end(content, at)?,
            brace @ ('{' | '}') if next == Some(brace) => at += 2,
            '{' => {
                let close = at + content[at..].iter().position(|c| *c == '}')?;
                found.push(placeholder(content, at + 1, close)?);
                at = close + 1;
            }
            '}' => return None,
            _ => at += 1,
        }
    }
    Some(found)
}

/// Where the escape that starts at `at` ends.
fn escape_end(content: &[char], at: usize) -> Option<usize> {
    match content.get(at + 1)? {
        'x' => None,
        'u' => {
            let close = at + content[at..].iter().position(|c| *c == '}')?;
            let digits: String = content.get(at + UNICODE_OPENING.len()..close)?.iter().filter(|c| **c != '_').collect();
            (u32::from_str_radix(&digits, HEX_RADIX).ok()? >= BEYOND_ASCII).then_some(close + 1)
        }
        _ => Some(at + 2),
    }
}

/// The placeholder whose inside is `content[from..to]`.
fn placeholder(content: &[char], from: usize, to: usize) -> Option<Placeholder> {
    let inner = &content[from..to];
    let colon = inner.iter().position(|c| *c == ':');
    let argument = &inner[..colon.unwrap_or(inner.len())];
    let length = argument.iter().rposition(|c| !c.is_whitespace()).map_or(0, |last| last + 1);
    let value = named(&argument[..length], from)?;
    let mut found = Placeholder { value, counts: Vec::new(), star: false, debug: false };
    if let Some(colon) = colon {
        specification(&mut found, &inner[colon + 1..], from + colon + 1)?;
    }
    Some(found)
}

/// Reads `[[fill]align][sign]['#']['0'][width]['.' precision]type`, which starts at `from`.
fn specification(found: &mut Placeholder, spec: &[char], from: usize) -> Option<()> {
    let mut at = match spec {
        [_, align, ..] if ALIGNMENTS.contains(align) => 2,
        [align, ..] if ALIGNMENTS.contains(align) => 1,
        _ => 0,
    };
    at += usize::from(matches!(spec.get(at), Some('+' | '-')));
    at += usize::from(spec.get(at) == Some(&'#'));
    at += usize::from(spec.get(at) == Some(&'0') && spec.get(at + 1) != Some(&'$'));
    at = count(found, spec, at, from)?;
    if spec.get(at) == Some(&'.') {
        found.star = spec.get(at + 1) == Some(&'*');
        at = if found.star { at + 2 } else { count(found, spec, at + 1, from)? };
    }
    let written: String = spec.get(at..)?.iter().collect();
    let written = written.trim_end();
    found.debug = matches!(written, "?" | "x?" | "X?");
    (found.debug || written.chars().all(char::is_alphabetic)).then_some(())
}

/// Reads the width or precision at `at`, keeping the argument of one that ends in `$`; where it ends.
/// A word with no `$` after it is the type.
fn count(found: &mut Placeholder, spec: &[char], at: usize, from: usize) -> Option<usize> {
    let word = spec.get(at..)?.iter().take_while(|c| c.is_alphanumeric() || **c == '_').count();
    let end = at + word;
    if word > 0 && spec.get(end) == Some(&'$') {
        found.counts.push(named(&spec[at..end], from + at)?);
        return Some(end + 1);
    }
    let digits = spec[at..end].iter().take_while(|c| c.is_ascii_digit()).count();
    Some(at + digits)
}

/// The argument that `written`, which starts at `at`, names.
fn named(written: &[char], at: usize) -> Option<Named> {
    let name: String = written.iter().collect();
    match written.first() {
        None => Some(Named::Next),
        Some(first) if first.is_ascii_digit() => name.parse().ok().map(Named::Index),
        Some(_) => written.iter().all(|c| c.is_alphanumeric() || *c == '_').then_some(Named::Name { name, at }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(content: &str) -> Option<Vec<Placeholder>> {
        placeholders(&content.chars().collect::<Vec<_>>(), false)
    }

    fn debug(content: &str) -> Vec<bool> {
        read(content).unwrap_or_default().iter().map(|p| p.debug).collect()
    }

    fn name(name: &str, at: usize) -> Named {
        Named::Name { name: name.to_owned(), at }
    }

    #[test]
    fn debug_is_told_from_the_type_at_the_end_of_the_specification() {
        assert_eq!(debug("{:?} {x:?} {0:#?} {:>10?} {x:>10?} {:02x?} {:X?} {:? }"), [true; 8]);
        assert_eq!(debug("{} {x} {0} {:>10} {:x} {:?<5} {:?<}"), [false; 7]);
    }

    #[test]
    fn escaped_braces_are_no_placeholder() {
        assert_eq!(read("{{}} {{x:?}}"), Some(Vec::new()));
        assert_eq!(debug("{{{:?}}}"), [true]);
    }

    #[test]
    fn the_value_and_the_counts_of_a_placeholder_are_told_apart() {
        let found = read("{:>1$} {:.*} {2:w$.p$?}").unwrap_or_default();
        assert_eq!(found[0].counts, [Named::Index(1)]);
        assert!(found[1].star && found[1].value == Named::Next);
        assert_eq!(found[2].value, Named::Index(2));
        assert_eq!(found[2].counts, [name("w", 16), name("p", 19)]);
        assert_eq!(read("{:0$}").unwrap_or_default()[0].counts, [Named::Index(0)]);
        assert_eq!(read("{:05}").unwrap_or_default()[0].counts, []);
        assert_eq!(read("a {who:?}").unwrap_or_default()[0].value, name("who", 3));
    }

    #[test]
    fn what_cannot_be_read_gives_nothing() {
        for content in ["{", "}", "{:?", "{a.b}", "{x:??}", "\\x7b:?}", "\\u{7b}:?}"] {
            assert_eq!(read(content), None, "{content}");
        }
    }

    #[test]
    fn an_escape_is_no_placeholder() {
        assert_eq!(debug("\\\" \\u{1F600} \\n {:?}"), [true]);
        let raw: Vec<char> = "\\{:?}".chars().collect();
        assert_eq!(placeholders(&raw, true).map(|found| found.len()), Some(1));
    }
}
