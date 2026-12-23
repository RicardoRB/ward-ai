//! Comparisons of written code with a name of the source, on the text itself: a pattern made from
//! the name would be compiled again for every name.

/// The characters of an assignment operator before its `=`, for the one-character operators.
const COMPOUND: [char; 8] = ['-', '+', '*', '/', '%', '&', '|', '^'];
const SHIFTS: [&str; 3] = [">>>=", ">>=", "<<="];
const STEPS: [&str; 2] = ["++", "--"];

/// An ASCII letter, a digit or `_`.
#[must_use]
pub const fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

const fn in_name(c: char) -> bool {
    is_word(c) || c == '$'
}

/// Every place of `needle` in `text`, as the text before it and the text after it.
pub fn places<'t>(text: &'t str, needle: &'t str) -> impl Iterator<Item = (&'t str, &'t str)> {
    let mut from = 0;
    std::iter::from_fn(move || {
        let at = from + text.get(from..)?.find(needle)?;
        from = at + text[at..].chars().next().map_or(1, char::len_utf8);
        Some((&text[..at], &text[at + needle.len()..]))
    })
}

/// Whether `text` names `name` as a whole word that no `.` precedes.
#[must_use]
pub fn names_word(text: &str, name: &str) -> bool {
    places(text, name)
        .any(|(before, after)| !before.ends_with(|c| in_name(c) || c == '.') && !after.starts_with(in_name))
}

/// Whether `needle` is in `text` where no word character and no `.` precedes it.
#[must_use]
pub fn starts_word(text: &str, needle: &str) -> bool {
    places(text, needle).any(|(before, _)| !before.ends_with(|c| is_word(c) || c == '.'))
}

/// Whether `text` calls `method` with no receiver or on `this`.
#[must_use]
pub fn calls_own(text: &str, method: &str) -> bool {
    places(text, &format!("{method}("))
        .any(|(before, _)| !before.ends_with(|c| is_word(c) || c == '.') || before.ends_with("this."))
}

/// Whether the expression `text` starts with a plain assignment to `name` or `this.name`.
#[must_use]
pub fn assigns_own(text: &str, name: &str) -> bool {
    [Some(text), text.strip_prefix("this.")]
        .into_iter()
        .flatten()
        .any(|target| target.strip_prefix(name).is_some_and(is_plain_assignment))
}

/// Whether the expression `text` writes `name`, alone or after one qualifier: it assigns it, with
/// any operator, or steps it before or after its use.
#[must_use]
pub fn writes(text: &str, name: &str) -> bool {
    let written_after = targets(text)
        .any(|target| target.strip_prefix(name).is_some_and(starts_with_write));
    written_after
        || STEPS
            .iter()
            .filter_map(|step| text.strip_prefix(step))
            .any(|operand| targets(operand).any(|target| target == name))
}

/// `text`, and `text` without its first qualifier.
fn targets(text: &str) -> impl Iterator<Item = &str> {
    let unqualified = text
        .split_once('.')
        .filter(|(qualifier, _)| !qualifier.is_empty() && qualifier.chars().all(in_name))
        .map(|(_, rest)| rest);
    std::iter::once(text).chain(unqualified)
}

fn is_plain_assignment(rest: &str) -> bool {
    rest.strip_prefix('=')
        .is_some_and(|value| !value.starts_with('='))
}

fn starts_with_write(rest: &str) -> bool {
    is_plain_assignment(rest)
        || rest.strip_prefix(COMPOUND).is_some_and(|value| value.starts_with('='))
        || SHIFTS.iter().chain(&STEPS).any(|operator| rest.starts_with(operator))
}

#[cfg(test)]
mod tests {
    use super::{assigns_own, calls_own, names_word, starts_word, writes};
    use ward_analysis_engine::domain::regex::Builtin;

    const NAMES: [&str; 7] = ["a", "ab", "a$b", "$", "é", "aba", "this"];

    /// Texts with every name in many surroundings, each written once alone and once twice.
    fn texts() -> Vec<String> {
        let before = [
            "", "x", "$", "é", ".", "x.", "this.", "x.y.", "x$.", "é.", "(", "++", "--", "++x.",
            "++this.", "--x.y.", "+", " ", " x . ", "!", "new", ".new", "(new", "\n",
        ];
        let after = [
            "", "x", "$", "é", ".", ".x", "(", "()", "<", "=", "=1", "==1", "= =", "+=1", "-=1",
            "*=1", "/=1", "%=1", "&=1", "|=1", "^=1", ">>=1", ">>>=1", ">>>>=1", "<<=1", "<<<=1",
            "<=1", ">=1", "!=1", "++", "--", "+-", " ", " = 1", ")", ";", "\n",
        ];
        let mut texts: Vec<String> = before
            .iter()
            .flat_map(|start| after.iter().map(move |end| format!("{start}{end}")))
            .collect();
        for name in NAMES {
            for start in before {
                for end in after {
                    texts.push(format!("{start}{name}{end}"));
                    texts.push(format!("{start}{name}{end}{name}{end}"));
                    texts.push(format!("{start}{name}{name}{end}"));
                }
            }
        }
        texts
    }

    /// Fails unless `compare` answers like the pattern that `pattern` makes from the quoted name.
    fn agrees(pattern: impl Fn(&str) -> String, compare: impl Fn(&str, &str) -> bool) {
        let texts = texts();
        for name in NAMES.into_iter().chain([""]) {
            let expected = Builtin::new(&pattern(&format!("\\Q{name}\\E")));
            let mut found = 0;
            for text in &texts {
                let matched = expected.is_match(text);
                assert_eq!(compare(text, name), matched, "{name:?} in {text:?}");
                found += usize::from(matched);
            }
            assert!(found > 0 && found < texts.len(), "{name:?} tells nothing apart");
        }
    }

    #[test]
    fn a_write_is_what_the_pattern_of_the_name_matches() {
        agrees(
            |q| {
                format!(
                    "^([\\w$]+\\.)?{q}(=(?!=)|[-+*/%&|^]=|>>>?=|<<=|\\+\\+|--)|^(\\+\\+|--)([\\w$]+\\.)?{q}\\z"
                )
            },
            writes,
        );
    }

    #[test]
    fn an_own_assignment_is_what_the_pattern_of_the_name_matches() {
        agrees(|q| format!("^(this\\.)?{q}=(?!=)"), assigns_own);
    }

    #[test]
    fn an_own_call_is_what_the_pattern_of_the_name_matches() {
        agrees(|q| format!("(?:(?<![\\w.])|(?<=this\\.)){q}\\("), calls_own);
    }

    #[test]
    fn a_whole_word_is_what_the_pattern_of_the_name_matches() {
        agrees(|q| format!("(?<![\\w$.]){q}(?![\\w$])"), names_word);
    }

    #[test]
    fn the_start_of_a_word_is_what_the_pattern_of_the_name_matches() {
        agrees(|q| format!("(?<![\\w.])new{q}[(<]|(?<![\\w.]){q}\\."), |text, name| {
            [format!("new{name}("), format!("new{name}<"), format!("{name}.")]
                .iter()
                .any(|needle| starts_word(text, needle))
        });
    }
}
