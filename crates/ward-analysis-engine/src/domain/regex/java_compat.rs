//! Translates a `java.util.regex` pattern into a `fancy-regex` pattern that matches like Java.
//!
//! Java differs from the Rust engines in four places that the rule patterns use:
//! `$` (also matches before a final line terminator), `.` (skips `\r`, `\x{85}`, `\x{2028}` and
//! `\x{2029}`, not only `\n`), and `\w \d \s \b` with their negations (ASCII in Java, Unicode in
//! Rust). `\Q..\E` and `\Z` are Java-only. The translation walks the pattern token by token, so
//! escapes, character classes and groups are never touched by accident.

use super::properties;

/// Java's `$` without `(?m)`: the end of the input, or just before a final line terminator.
const END: &str = r"(?=(?:\r\n|[\n\r\x{85}\x{2028}\x{2029}])?\z)";
/// Java's `.` without `(?s)`.
const DOT: &str = r"[^\n\r\x{85}\x{2028}\x{2029}]";
/// The characters of Java's `\s`.
const SPACE: &str = r" \t\n\x0B\f\r";
/// Java's `\b`, ASCII: `fancy-regex` rejects `(?-u:\b)`, so it is two look-arounds.
const BOUNDARY: &str = r"(?:(?<=[A-Za-z0-9_])(?![A-Za-z0-9_])|(?<![A-Za-z0-9_])(?=[A-Za-z0-9_]))";
/// Java's `\B`, ASCII.
const NOT_BOUNDARY: &str =
    r"(?:(?<=[A-Za-z0-9_])(?=[A-Za-z0-9_])|(?<![A-Za-z0-9_])(?![A-Za-z0-9_]))";
/// The characters of Java's `\h`.
const HORIZONTAL: &str = r" \t\x{A0}\x{1680}\x{180e}\x{2000}-\x{200a}\x{202f}\x{205f}\x{3000}";
/// The characters of Java's `\v`.
const VERTICAL: &str = r"\n\x0B\f\r\x{85}\x{2028}\x{2029}";
/// Java's `\R`: a line break, `\r\n` as one.
const LINE_BREAK: &str = r"(?:\r\n|[\n\x0B\f\r\x{85}\x{2028}\x{2029}])";
const WORD: &str = "A-Za-z0-9_";
const DIGIT: &str = "0-9";

/// Returns `pattern` with Java's meaning of `$`, `.`, `\w \W \d \D \s \S \b \B`, `\Z` and `\Q..\E`.
pub fn java_compat(pattern: &str) -> String {
    let chars: Vec<char> = pattern.chars().collect();
    let mut out = String::with_capacity(pattern.len() * 2);
    let mut dot_all = vec![false];
    let mut class_depth = 0_usize;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' && i + 1 < chars.len() {
            i += escape(&chars, i, class_depth > 0, &mut out);
            continue;
        }
        if class_depth > 0 {
            class_depth = in_class(&chars, &mut i, class_depth, &mut out);
            continue;
        }
        match c {
            '[' => {
                class_depth = 1;
                out.push('[');
                i += 1;
                let negated = chars.get(i) == Some(&'^');
                if negated {
                    out.push('^');
                    i += 1;
                }
                if chars.get(i) == Some(&']') {
                    out.push_str("\\]");
                    i += 1;
                }
            }
            '.' if !dot_all.last().copied().unwrap_or(false) => {
                out.push_str(DOT);
                i += 1;
            }
            '$' => {
                out.push_str(END);
                i += 1;
            }
            '(' => i += open_group(&chars, i, &mut dot_all, &mut out),
            ')' => {
                if dot_all.len() > 1 {
                    dot_all.pop();
                }
                out.push(')');
                i += 1;
            }
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// Copies one character of a class, tracking nested classes; returns the new depth.
fn in_class(chars: &[char], i: &mut usize, depth: usize, out: &mut String) -> usize {
    let c = chars[*i];
    *i += 1;
    out.push(c);
    match c {
        '[' => {
            if chars.get(*i) == Some(&'^') {
                out.push('^');
                *i += 1;
            }
            depth + 1
        }
        ']' => depth - 1,
        _ => depth,
    }
}

/// Translates the escape at `chars[at]`; returns how many characters it consumed.
fn escape(chars: &[char], at: usize, in_class: bool, out: &mut String) -> usize {
    let c = chars[at + 1];
    match c {
        'Q' => quote(chars, at, out),
        'w' => class_escape(WORD, false, in_class, out),
        'W' => class_escape(WORD, true, in_class, out),
        'd' => class_escape(DIGIT, false, in_class, out),
        'D' => class_escape(DIGIT, true, in_class, out),
        's' => class_escape(SPACE, false, in_class, out),
        'S' => class_escape(SPACE, true, in_class, out),
        'h' => class_escape(HORIZONTAL, false, in_class, out),
        'H' => class_escape(HORIZONTAL, true, in_class, out),
        'v' => class_escape(VERTICAL, false, in_class, out),
        'V' => class_escape(VERTICAL, true, in_class, out),
        'p' | 'P' => property(chars, at, in_class, out),
        'R' if !in_class => {
            out.push_str(LINE_BREAK);
            2
        }
        'b' if !in_class => {
            out.push_str(BOUNDARY);
            2
        }
        'B' if !in_class => {
            out.push_str(NOT_BOUNDARY);
            2
        }
        'Z' if !in_class => {
            out.push_str(END);
            2
        }
        _ => {
            out.push('\\');
            out.push(c);
            2
        }
    }
}

/// The characters of `\p{` that come before the name of a property.
const PROPERTY_OPENING: usize = 3;

/// `\p{javaXxx}` and `\p{InBlock}` (and the `\P` forms) as class members; any other property is copied.
fn property(chars: &[char], at: usize, in_class: bool, out: &mut String) -> usize {
    let negated = chars[at + 1] == 'P';
    let named = (chars.get(at + 2) == Some(&'{')).then(|| chars[at + PROPERTY_OPENING..].iter().position(|c| *c == '}')).flatten();
    let members = named.and_then(|length| properties::members(&chars[at + PROPERTY_OPENING..at + PROPERTY_OPENING + length].iter().collect::<String>()).map(|m| (m, length)));
    match members {
        Some((members, length)) => {
            class_escape(&members, negated, in_class, out);
            length + PROPERTY_OPENING + 1
        }
        None => {
            out.push('\\');
            out.push(chars[at + 1]);
            2
        }
    }
}

/// A shorthand class as ASCII members: bare inside a class, bracketed outside.
fn class_escape(members: &str, negated: bool, in_class: bool, out: &mut String) -> usize {
    match (in_class, negated) {
        (true, false) => out.push_str(members),
        (true, true) => out.push_str(&format!("[^{members}]")),
        (false, false) => out.push_str(&format!("[{members}]")),
        (false, true) => out.push_str(&format!("[^{members}]")),
    }
    2
}

/// `\Q..\E`: the characters in between, escaped one by one.
fn quote(chars: &[char], at: usize, out: &mut String) -> usize {
    let mut i = at + 2;
    while i < chars.len() && !(chars[i] == '\\' && chars.get(i + 1) == Some(&'E')) {
        if "\\.+*?()|[]{}^$#&-~".contains(chars[i]) {
            out.push('\\');
        }
        out.push(chars[i]);
        i += 1;
    }
    (i + 2).min(chars.len() + 2) - at
}

/// Copies a `(` and the group prefix up to its flags; tracks `(?s)` and `(?s:` scopes.
fn open_group(chars: &[char], at: usize, dot_all: &mut Vec<bool>, out: &mut String) -> usize {
    let inherited = dot_all.last().copied().unwrap_or(false);
    let mut i = at + 1;
    out.push('(');
    if chars.get(i) != Some(&'?') {
        dot_all.push(inherited);
        return 1;
    }
    let mut flags = String::new();
    let mut j = i + 1;
    while j < chars.len() && (chars[j].is_ascii_alphabetic() || chars[j] == '-') {
        flags.push(chars[j]);
        j += 1;
    }
    let scoped = match chars.get(j) {
        Some(':') => Some(true),
        Some(')') if !flags.is_empty() => Some(false),
        _ => None,
    };
    let Some(scoped) = scoped else {
        dot_all.push(inherited);
        return 1;
    };
    let on = flag_state(&flags, inherited);
    out.push('?');
    out.push_str(&flags);
    i = j;
    if scoped {
        dot_all.push(on);
    } else if let Some(last) = dot_all.last_mut() {
        *last = on;
    }
    out.push(chars[i]);
    // A `(?s)` group closes at once, so it must not leave a scope on the stack.
    i + 1 - at
}

/// The dot-all state after `flags` such as `s`, `-s` or `i-s`.
fn flag_state(flags: &str, before: bool) -> bool {
    let (on, off) = flags.split_once('-').unwrap_or((flags, ""));
    if off.contains('s') {
        false
    } else if on.contains('s') {
        true
    } else {
        before
    }
}

#[cfg(test)]
mod tests {
    use super::java_compat;
    use fancy_regex::Regex;

    fn found(pattern: &str, text: &str) -> bool {
        Regex::new(&java_compat(pattern))
            .unwrap()
            .is_match(text)
            .unwrap()
    }

    #[test]
    fn java_properties_and_blocks_translate_inside_and_outside_a_class() {
        assert!(found(r"get(\p{javaUpperCase}\w*)", "getName"));
        assert!(!found(r"^get(\p{javaUpperCase}\w*)", "getname"));
        assert!(found(r"\p{InCombiningDiacriticalMarks}+", "e\u{301}"));
        assert!(found(r"[a\p{InBasicLatin}]", "z"));
        assert!(found(r"\P{InBasicLatin}", "\u{301}"));
        assert!(!found(r"\P{InBasicLatin}", "z"));
    }

    #[test]
    fn dollar_matches_before_a_final_line_terminator_only() {
        assert!(found("a$", "a"));
        assert!(found("a$", "a\n"));
        assert!(found("a$", "a\r\n"));
        assert!(found("a$", "a\r"));
        assert!(found("a$", "a\u{2028}"));
        assert!(!found("a$", "a\nb"));
        assert!(!found("a$", "a\n\n"));
    }

    #[test]
    fn dollar_in_a_class_or_escaped_is_a_literal() {
        assert!(found(r"[$]", "$"));
        assert!(found(r"a\$", "a$"));
        assert!(!found(r"a\$", "a"));
    }

    #[test]
    fn dot_skips_every_java_line_terminator() {
        for terminator in ["\n", "\r", "\u{85}", "\u{2028}", "\u{2029}"] {
            assert!(!found("^.$", terminator), "{terminator:?}");
        }
        assert!(found("^.$", "x"));
        assert!(found("^.$", "\u{e9}"));
    }

    #[test]
    fn dot_all_flag_makes_the_dot_match_everything() {
        assert!(found("(?s)^.$", "\n"));
        assert!(found("(?s:a.)b", "a\nb"));
        assert!(!found("(?s:a)^.$", "\n"));
        assert!(!found("(?s)(?-s:a.)b", "a\nb"));
    }

    #[test]
    fn word_digit_space_are_ascii() {
        assert!(found(r"^\w+$", "ab_9"));
        assert!(!found(r"^\w+$", "\u{e9}"));
        assert!(!found(r"\d", "\u{663}"));
        assert!(found(r"\d", "7"));
        assert!(!found(r"\s", "\u{a0}"));
        assert!(found(r"\s", "\x0B"));
    }

    #[test]
    fn negations_are_ascii_too() {
        assert!(found(r"\W", "\u{e9}"));
        assert!(!found(r"\W", "a"));
        assert!(found(r"\D", "\u{663}"));
        assert!(found(r"\S", "\u{a0}"));
        assert!(!found(r"\S", " "));
    }

    #[test]
    fn shorthands_work_inside_character_classes() {
        assert!(found(r"^[\w.-]+$", "a.b-c_1"));
        assert!(!found(r"^[\w.-]+$", "\u{e9}"));
        assert!(found(r"^[\s,]+$", " ,\t"));
        assert!(found(r"^[^\W]+$", "ab"));
        assert!(!found(r"^[^\W]+$", "\u{e9}"));
        assert!(found(r"^[\D]$", "\u{663}"));
        assert!(found(r"^[a[\d]]$", "5"));
    }

    #[test]
    fn word_boundary_is_ascii() {
        assert!(found(r"\bfoo\b", "x foo y"));
        assert!(found(r"\bfoo\b", "\u{e9}foo"));
        assert!(!found(r"\bfoo\b", "xfoo"));
        assert!(found(r"\Boo", "foo"));
    }

    #[test]
    fn line_break_and_whitespace_shorthands_have_the_java_meaning() {
        assert!(found(r"^\R$", "\r\n"));
        assert!(found(r"^\R$", "\u{2028}"));
        assert!(!found(r"^\R$", "a"));
        assert!(found(r"^\v$", "\x0B"));
        assert!(!found(r"^\V$", "\n"));
        assert!(found(r"^\h$", "\u{a0}"));
        assert!(!found(r"^\h$", "\n"));
        assert!(found(r"^\H$", "a"));
        assert!(found(r"^[\h\v]+$", " \n"));
    }

    #[test]
    fn escaped_backslash_is_not_a_shorthand() {
        assert!(found(r"^\\w$", "\\w"));
        assert!(found(r"^\\.$", "\\x"));
        assert!(!found(r"^\\.$", "\\\n"));
    }

    #[test]
    fn quote_block_is_literal() {
        assert!(found(r"^\Qa.b$\E$", "a.b$"));
        assert!(!found(r"^\Qa.b\E$", "axb"));
        assert!(found(r"^\Qa\w", "a\\w"));
        assert!(found(r"^[\Q]\E]$", "]"));
    }

    #[test]
    fn capital_z_is_the_java_end() {
        assert!(found(r"a\Z", "a\n"));
        assert!(!found(r"a\Z", "a\nb"));
    }

    #[test]
    fn groups_and_lookarounds_pass_through() {
        assert!(found(r"(?<=a)b", "ab"));
        assert!(found(r"(?<n>a)\k<n>", "aa"));
        assert!(found(r"(?i)A", "a"));
        assert!(found(r"(?:a|b)+$", "ab\n"));
    }
}
