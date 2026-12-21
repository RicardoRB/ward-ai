//! A TOML syntax error in the words and position 0.12.x reports, from the parser's message and
//! the byte span it points at: `Unexpected end of line, expected ] (line 2, column 8)`.
//! An error kind without a rule keeps the parser's message, with the position appended.

/// The 0.12.x text of `error`, found while parsing `text`, with its position.
pub fn describe(text: &str, error: &toml::de::Error) -> String {
    match parts(text, error) {
        Some((described, line, column)) => format!("{described} (line {line}, column {column})"),
        None => error.message().to_owned(),
    }
}

/// The 0.12.x text of `error` and its 1-based line and column, when the parser gives a position.
pub fn parts(text: &str, error: &toml::de::Error) -> Option<(String, usize, usize)> {
    let (described, position) = located(text, error)?;
    let (line, column) = line_column(text, position);
    Some((described, line, column))
}

/// The 0.12.x text of `error` without its position, as init reports a project file.
pub fn message(text: &str, error: &toml::de::Error) -> String {
    located(text, error).map_or_else(|| error.message().to_owned(), |(described, _)| described)
}

fn located(text: &str, error: &toml::de::Error) -> Option<(String, usize)> {
    let span = error.span()?;
    let message = error.message();
    let at = span.start.min(text.len());
    if let Some(open) = open_string(text, at) {
        return Some(open);
    }
    Some(translate(text, message, at, &text[at..span.end.min(text.len())]).unwrap_or_else(|| (message.to_owned(), at)))
}

/// What one family of translations made of a message.
enum Translation {
    /// The family does not know the message; the next one is asked.
    Unmatched,
    /// The family knows the message: its text and position, or `None` when it has none to give.
    Matched(Option<(String, usize)>),
}

fn translate(text: &str, message: &str, at: usize, spanned: &str) -> Option<(String, usize)> {
    let families: [&dyn Fn() -> Translation; 4] = [
        &|| translate_first(text, message, at),
        &|| translate_second(text, message, at, spanned),
        &|| translate_third(text, message, at),
        &|| translate_fourth(text, message, at),
    ];
    for family in families {
        if let Translation::Matched(found) = family() {
            return found;
        }
    }
    None
}

/// Where the month, the day, the minutes and the seconds start in a date or time value
/// (`YYYY-MM-DD`, `HH:MM:SS`), and how long the date part and the year are.
const MONTH_AT: usize = 5;
const DAY_AT: usize = 8;
const MINUTE_AT: usize = 3;
const SECOND_AT: usize = 6;
const DATE_PART_LEN: usize = 2;
const YEAR_LEN: usize = 4;
/// Where the time starts in a date-time value (`YYYY-MM-DDT`).
const TIME_AT: usize = 11;
/// The quotes that open or close a multi-line string.
const MULTILINE_QUOTES: usize = 3;

fn date(at: usize, part: &str, range: &str, offset: usize) -> Option<(String, usize)> {
    Some((format!("Invalid {part} (valid range {range})"), at + offset))
}

fn translate_first(text: &str, message: &str, at: usize) -> Translation {
    Translation::Matched(match message {
        "duplicate key" => duplicate(text, at),
        "unclosed table, expected `]`" => {
            let found = at + text[at..].find(|c: char| c != ' ' && c != '\t').unwrap_or(0);
            Some((format!("{}, expected ]", unexpected(text, found)), found))
        }
        "floating-point number overflowed" => Some(("Float is too large".to_owned(), value_start(text, at))),
        "invalid date, expected a two-digit month (MM)" => date(at, "month", "01..12", MONTH_AT),
        "invalid time, expected hour" => {
            let end = value_start(text, at) + token(&text[value_start(text, at)..]).len();
            Some((format!("{}, expected a date/time", unexpected(text, end)), end))
        }
        "invalid basic string, expected non-double-quote visible characters, `\\`" => text[at..].chars().next().map(|c| (format!("Unexpected '\\u{:04x}', expected \" or a character", u32::from(c)), at)),
        "missing inline table opening, expected `{`" if text[at..].starts_with('}') && text[..at].trim_end().ends_with(',') => Some(("Unexpected '}', expected ], a value, or a newline".to_owned(), at)),
        _ if message.starts_with("cannot extend value of type") => not_a_table(text, at),
        "unclosed array, expected `]`" => unclosed(text, at, ('[', "] or a comma", "] or a value"), "array"),
        "unclosed inline table, expected `}`" => unclosed(text, at, ('{', "} or a comma", "a key or }"), "inline table"),
        _ => return Translation::Unmatched,
    })
}

fn translate_second(text: &str, message: &str, at: usize, spanned: &str) -> Translation {
    Translation::Matched(match message {
        "invalid basic string, expected `\"`" if text[..at].ends_with('\\') => Some(("Unexpected '\\\\', expected \" or a character".to_owned(), at - 1)),
        "invalid basic string, expected `\"`" => Some((format!("{}, expected \" or a character", unexpected(text, at)), at)),
        "invalid literal string, expected `'`" => Some(literal(text, at)),
        "invalid boolean, expected `true`" | "invalid boolean, expected `false`" => boolean(text, value_start(text, at)),
        "missing comma between array elements, expected `,`" => Some((format!("Unexpected '{}', expected ], a comma, or a newline", word(&text[at..])), at)),
        "invalid offset, expected hours between 00 and 23" => offset(text, value_start(text, at)),
        "string values must be quoted, expected literal string" if spanned.is_empty() => Some((format!("{}, expected a value", unexpected(text, at)), at)),
        "invalid multi-line basic string, expected `\"`" => Some((format!("{}, expected \"\"\" or a character", unexpected(text, at)), at)),
        "invalid multi-line literal string, expected `'`" => Some((format!("{}, expected '''", unexpected(text, at)), at)),
        "unexpected leading zero, expected nothing" => Some(("Leading zeros are not allowed".to_owned(), at)),
        _ => return Translation::Unmatched,
    })
}

fn translate_third(text: &str, message: &str, at: usize) -> Translation {
    Translation::Matched(match message {
        "extra comma in array, expected value" => Some((format!("{}, expected ], a value, or a newline", unexpected(text, at)), at)),
        "key with no value, expected `=`" if text[at..].starts_with(['\n', '\r']) || at == text.len() => Some((format!("{}, expected . or =", unexpected(text, at)), at)),
        "key with no value, expected `=`" => Some((format!("Unexpected '{}', expected . or =", word(&text[at..])), at)),
        "unclosed array table, expected `]`" if at > 0 && text[..at].ends_with(']') => Some(("Unexpected ']', expected ]] or .".to_owned(), at - 1)),
        "extra assignment between key-value pairs, expected `,`" => key_before(text, at).map(|key| (format!("Unexpected '{}', expected }}, a comma, or a newline", token(&text[key..])), key)),
        "invalid time, expected minute between 00 and 59" => date(at, "minutes", "00..59", time_offset(text, at) + MINUTE_AT),
        "invalid time, expected second between 00 and 60" => date(at, "seconds", "00..59", time_offset(text, at) + SECOND_AT),
        "string values must be quoted, expected literal string" | "integer number overflowed" | "`_` may only go between digits, expected nothing" => number(text, value_start(text, at)),
        _ if NUMBER_ERRORS.iter().any(|prefix| message.starts_with(prefix)) => number(text, value_start(text, at)),
        _ if message.starts_with("too few unicode value digits") || message.starts_with("invalid unicode") || message.starts_with("invalid value, expected unicode") => text[..at].rfind('\\').map(|escape| ("Invalid unicode escape sequence".to_owned(), escape)),
        _ => return Translation::Unmatched,
    })
}

fn translate_fourth(text: &str, message: &str, at: usize) -> Translation {
    Translation::Matched(match message {
        "unexpected key or value, expected newline, `#`" if header_closed_twice(text, at) => Some(("Unexpected ']]', expected ] or .".to_owned(), at - 1)),
        "extra `=`, expected nothing" => Some((format!("{}, expected a value", unexpected(text, at)), at)),
        "unexpected key or value, expected newline, `#`" => Some((format!("{}, expected a newline or end-of-input", unexpected(text, at)), at)),
        "unquoted keys cannot be empty, expected letters, numbers, `-`, `_`" => empty_key(text, at),
        "invalid date, expected month between 01 and 12" => date(at, "month", "01..12", MONTH_AT),
        "invalid date, expected day between 01 and 31" => date(at, "day", "01..28/31", DAY_AT),
        _ if message.starts_with("invalid date, expected day between 01 and ") => month_day(text, at),
        "invalid time, expected hour between 00 and 23" => date(at, "hour", "00..23", time_offset(text, at)),
        _ if message.starts_with("missing escaped value") && at > 0 => Some((format!("Invalid escape sequence '{}'", text.get(at - 1..=at).unwrap_or("\\")), at - 1)),
        _ if message.starts_with("invalid type: integer") => Some(("Integer is too large".to_owned(), at)),
        _ => return Translation::Unmatched,
    })
}

/// `Unexpected 'c'`, or the end of the line or of the input, at byte `at`.
fn unexpected(text: &str, at: usize) -> String {
    match text[at..].chars().next() {
        None => "Unexpected end of input".to_owned(),
        Some('\n' | '\r') => "Unexpected end of line".to_owned(),
        Some(quote @ ('"' | '\'')) => format!("Unexpected {quote}"),
        Some(other) => format!("Unexpected '{other}'"),
    }
}

/// An array or inline table left open at the end of the input, expecting the closing bracket or a
/// comma after an item, or a next item after the opening or a comma; the opening is named when it is
/// on an earlier line than the end.
fn unclosed(text: &str, at: usize, (open, after_item, after_separator): (char, &str, &str), kind: &str) -> Option<(String, usize)> {
    if !text[at..].trim().is_empty() {
        return None;
    }
    let opened = unmatched(&text[..at], open)?;
    let expected = if text[..at].trim_end().ends_with([open, ',']) { after_separator } else { after_item };
    let end = text.len();
    let clause = if line_column(text, opened).0 == line_column(text, end).0 {
        String::new()
    } else {
        let (line, column) = line_column(text, opened);
        format!("; the {kind} opened at line {line}, column {column} is unclosed")
    };
    Some((format!("Unexpected end of input, expected {expected}{clause}"), end))
}

/// The innermost `open` bracket that `text` leaves unclosed, outside strings.
fn unmatched(text: &str, open: char) -> Option<usize> {
    let close = if open == '[' { ']' } else { '}' };
    let mut stack = Vec::new();
    let mut quote = None;
    for (index, c) in text.char_indices() {
        match (quote, c) {
            (Some(q), _) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, _) if c == open => stack.push(index),
            (None, _) if c == close => {
                stack.pop();
            }
            _ => {}
        }
    }
    stack.pop()
}

/// A dotted key that goes through a value, which 0.12.x names with the value's first definition.
fn not_a_table(text: &str, at: usize) -> Option<(String, usize)> {
    let lines = lines(text);
    let index = lines.iter().rposition(|(start, _)| *start <= at)?;
    let (start, line) = lines[index];
    let indent = line.len() - line.trim_start().len();
    let key = unquoted_key(&text[start + indent..at + word(&text[at..]).len()]);
    let table = lines[..index].iter().rev().find_map(|(_, earlier)| header(earlier.trim()));
    let path = table.map_or_else(|| key.clone(), |table| format!("{table}.{key}"));
    let first = (0..index).find(|earlier| definition(&lines, *earlier).is_some_and(|(_, known)| known == path))?;
    let (first_line, first_column) = line_column(text, lines[first].0 + lines[first].1.len() - lines[first].1.trim_start().len());
    Some((format!("{key} is not a table (previously defined at line {first_line}, column {first_column})"), start + indent))
}

const NUMBER_ERRORS: [&str; 8] = ["invalid binary", "invalid octal", "invalid hexadecimal", "invalid fraction", "invalid exponent", "invalid mantissa", "invalid float", "integers with a radix cannot be signed"];
/// `[a]]`: a table header closed by `]]`, which 0.12.x reads as one token.
fn header_closed_twice(text: &str, at: usize) -> bool {
    let line_start = text[..at].rfind('\n').map_or(0, |index| index + 1);
    let line = text[line_start..at].trim_start();
    text[at..].starts_with(']') && line.ends_with(']') && line.starts_with('[') && !line.starts_with("[[")
}

const MONTHS: [&str; 12] = ["JANUARY", "FEBRUARY", "MARCH", "APRIL", "MAY", "JUNE", "JULY", "AUGUST", "SEPTEMBER", "OCTOBER", "NOVEMBER", "DECEMBER"];

/// A day the month does not have, which 0.12.x names: `Invalid date 'FEBRUARY 30'`.
fn month_day(text: &str, at: usize) -> Option<(String, usize)> {
    let value = token(&text[at..]);
    let month: usize = value.get(MONTH_AT..MONTH_AT + DATE_PART_LEN)?.parse().ok()?;
    let day: u32 = value.get(DAY_AT..DAY_AT + DATE_PART_LEN)?.parse().ok()?;
    Some((format!("Invalid date '{} {day}'", MONTHS.get(month.checked_sub(1)?)?), at + DAY_AT))
}

/// Where the time of a date-time or of a local time starts in the value at `at`.
fn time_offset(text: &str, at: usize) -> usize {
    if text[at..].as_bytes().get(YEAR_LEN) == Some(&b'-') { TIME_AT } else { 0 }
}

/// A zone offset out of range, at its sign.
fn offset(text: &str, start: usize) -> Option<(String, usize)> {
    let value = token(&text[start..]);
    let time = value.find(['T', 't', ' '])?;
    let sign = time + value[time..].rfind(['+', '-'])?;
    Some(("Invalid zone offset hours (valid range -18..+18)".to_owned(), start + sign))
}

/// `true` or `false` followed by more, or a word that is neither.
fn boolean(text: &str, start: usize) -> Option<(String, usize)> {
    let value = token(&text[start..]);
    if value != "true" && value != "false" {
        return Some((format!("{}, expected a value", unexpected(text, start)), start));
    }
    after_value(text, start, start + value.len() + text[start + value.len()..].find(|c: char| c != ' ' && c != '\t')?)
}

/// A literal string left open, or a bracket where the parser looked for one: after `=` a value is
/// missing, after a key its `=`.
fn literal(text: &str, at: usize) -> (String, usize) {
    let before = text[..at].trim_end();
    let expected = match text[at..].chars().next() {
        None | Some('\n' | '\r') => "'",
        Some(_) if before.ends_with('=') => "a value",
        Some(_) => ". or =",
    };
    (format!("{}, expected {expected}", unexpected(text, at)), at)
}

/// A one-line string that a line before byte `at` leaves open, which 0.12.x reports at that line's end.
fn open_string(text: &str, at: usize) -> Option<(String, usize)> {
    let mut start = 0;
    for line in text[..at].split_inclusive('\n') {
        let end = start + line.trim_end_matches(['\n', '\r']).len();
        if end >= at || !line.ends_with('\n') {
            return None;
        }
        match unclosed_quote(&text[start..end]) {
            Some(Quote::Multi) => return None,
            Some(Quote::Open(quote)) => return Some((format!("Unexpected end of line, expected {}", if quote == '"' { "\" or a character" } else { "'" }), end)),
            None => {}
        }
        start += line.len();
    }
    None
}

enum Quote {
    Open(char),
    Multi,
}

/// The quote a line leaves open, outside comments; a multi-line string ends the search.
fn unclosed_quote(line: &str) -> Option<Quote> {
    let mut chars = line.char_indices();
    while let Some((index, c)) = chars.next() {
        match c {
            '#' => return None,
            '"' | '\'' if line[index..].starts_with(&c.to_string().repeat(MULTILINE_QUOTES)) => return Some(Quote::Multi),
            '"' | '\'' => {
                let mut escaped = false;
                let closed = chars.by_ref().any(|(_, next)| {
                    let done = next == c && !(escaped && c == '"');
                    escaped = c == '"' && next == '\\' && !escaped;
                    done
                });
                if !closed {
                    return Some(Quote::Open(c));
                }
            }
            _ => {}
        }
    }
    None
}

/// A value 0.12.x reads as the longest number it can, then rejects what follows: nothing read is
/// `Unexpected 'c', expected a value`; otherwise the next token is unexpected after the value.
fn number(text: &str, start: usize) -> Option<(String, usize)> {
    let value = token(&text[start..]);
    if value == "true" || value == "false" {
        return boolean(text, start);
    }
    let read = number_prefix(value);
    if read == 0 {
        return Some((format!("{}, expected a value", unexpected(text, start)), start));
    }
    let rest = if read < value.len() { start + read } else { start + value.len() + text[start + value.len()..].find(|c: char| c != ' ' && c != '\t')? };
    after_value(text, start, rest)
}

/// What follows a complete value at byte `rest`, which 0.12.x rejects.
fn after_value(text: &str, start: usize, rest: usize) -> Option<(String, usize)> {
    let line_start = text[..start].rfind('\n').map_or(0, |index| index + 1);
    let before = text[line_start..start].trim_end();
    let expected = if before.ends_with(['[', ',']) && text[line_start..start].contains('[') { "], a comma, or a newline" } else { "a newline or end-of-input" };
    let found = match text[rest..].chars().next() {
        None | Some('\n' | '\r') => unexpected(text, rest),
        Some(_) => format!("Unexpected '{}'", word(&text[rest..])),
    };
    Some((format!("{found}, expected {expected}"), rest))
}

/// The token 0.12.x names: a run of letters, digits and `_`, or one other character.
fn word(text: &str) -> &str {
    let end = text.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(text.len());
    if end > 0 {
        return &text[..end];
    }
    text.chars().next().map_or("", |c| &text[..c.len_utf8()])
}

/// How many bytes of `value` form a TOML number: `nan` or `inf`, `0` before a radix letter, or
/// digits with a fraction and an exponent.
fn number_prefix(value: &str) -> usize {
    let sign = usize::from(value.starts_with(['+', '-']));
    let body = &value[sign..];
    if body.starts_with("nan") || body.starts_with("inf") {
        return sign + "nan".len();
    }
    let digits = |from: usize| body[from..].find(|c: char| !c.is_ascii_digit()).map_or(body.len(), |end| from + end);
    let whole = digits(0);
    if whole == 0 {
        return 0;
    }
    if body.starts_with('0') && body[1..].starts_with(['x', 'o', 'b']) {
        return sign + 1;
    }
    let mut end = whole;
    if body[end..].starts_with('.') && body[end + 1..].starts_with(|c: char| c.is_ascii_digit()) {
        end = digits(end + 1);
    }
    if body[end..].starts_with(['e', 'E']) {
        let exponent = end + 1 + usize::from(body[end + 1..].starts_with(['+', '-']));
        if body[exponent..].starts_with(|c: char| c.is_ascii_digit()) {
            end = digits(exponent);
        }
    }
    sign + end
}

/// Where the value at byte `at` starts: after the `=`, `[`, `,` or `{` before it on its line.
fn value_start(text: &str, at: usize) -> usize {
    let line_start = text[..at].rfind('\n').map_or(0, |index| index + 1);
    let after = text[line_start..at].rfind(['=', '[', ',', '{']).map_or(line_start, |index| line_start + index + 1);
    after + text[after..].find(|c: char| c != ' ' && c != '\t').unwrap_or(0)
}

/// The start of the key before the `=` at byte `at`.
fn key_before(text: &str, at: usize) -> Option<usize> {
    let before = text[..at].trim_end();
    let start = before.rfind(|c: char| c.is_whitespace() || matches!(c, ',' | '{')).map_or(0, |index| index + 1);
    (start < before.len()).then_some(start)
}

/// A key left out: before `=`, `Unexpected '='`; in a table header, an empty header or a dotted
/// key that ends early.
fn empty_key(text: &str, at: usize) -> Option<(String, usize)> {
    let before = text[..at].trim_end();
    if before.ends_with('.') {
        return Some((format!("{}, expected a key", unexpected(text, at)), at));
    }
    if before.ends_with('[') && text[at..].starts_with(']') {
        return Some(("Empty table key".to_owned(), before.len() - 1));
    }
    Some((format!("{}, expected a key, a table key, a newline, or end-of-input", unexpected(text, at)), at))
}

/// A key or table defined twice: its name as written, where it was defined first, and the start of
/// the line that repeats it.
fn duplicate(text: &str, at: usize) -> Option<(String, usize)> {
    if let Some(found) = inline_duplicate(text, at) {
        return Some(found);
    }
    let lines = lines(text);
    let index = lines.iter().rposition(|(start, _)| *start <= at)?;
    let (start, line) = lines[index];
    let indent = line.len() - line.trim_start().len();
    let (name, path) = definition(&lines, index)?;
    let implied = format!("{path}.");
    let first = (0..index).find(|earlier| definition(&lines, *earlier).is_some_and(|(_, known)| known == path || known.starts_with(&implied)))?;
    let (first_line, first_column) = line_column(text, lines[first].0 + lines[first].1.len() - lines[first].1.trim_start().len());
    Some((format!("{name} previously defined at line {first_line}, column {first_column}"), start + indent))
}

/// A key repeated inside one inline table, where 0.12.x points at the repeated key itself.
fn inline_duplicate(text: &str, at: usize) -> Option<(String, usize)> {
    let line_start = text[..at].rfind('\n').map_or(0, |index| index + 1);
    let open = line_start + text[line_start..at].rfind('{')?;
    let at = text[..at].trim_end_matches(|c: char| c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | '"' | '\'')).len();
    let name = token(&text[at..]);
    let first = (open + 1..at).find(|index| text[*index..].starts_with(name) && text[..*index].trim_end().ends_with(['{', ',']) && text[index + name.len()..].trim_start().starts_with('='))?;
    let (line, column) = line_column(text, first);
    Some((format!("{name} previously defined at line {line}, column {column}"), at))
}

/// What line `index` defines, as written and as a full dotted path: a table header, or a key under
/// the header above it.
fn definition(lines: &[(usize, &str)], index: usize) -> Option<(String, String)> {
    let line = lines[index].1.trim();
    if let Some(header) = header(line) {
        return Some((header.clone(), header));
    }
    let key = line.split_once('=')?.0.trim();
    if key.is_empty() || key.starts_with('#') {
        return None;
    }
    let key = &unquoted_key(key);
    let table = lines[..index].iter().rev().find_map(|(_, earlier)| header(earlier.trim()));
    Some((key.clone(), table.map_or_else(|| key.clone(), |table| format!("{table}.{key}"))))
}

fn header(line: &str) -> Option<String> {
    let inner = line.strip_prefix("[[").and_then(|rest| rest.split_once("]]")).or_else(|| line.strip_prefix('[').and_then(|rest| rest.split_once(']')))?.0;
    Some(unquoted_key(inner))
}

/// A dotted key with its parts trimmed and unquoted.
fn unquoted_key(key: &str) -> String {
    key.split('.').map(|part| part.trim().trim_matches(['"', '\''])).collect::<Vec<_>>().join(".")
}

/// The value token that starts `text`: up to whitespace, a comma or a closing bracket.
fn token(text: &str) -> &str {
    let end = text.find(|c: char| c.is_whitespace() || matches!(c, ',' | ']' | '}' | '=')).unwrap_or(text.len());
    &text[..end]
}

fn lines(text: &str) -> Vec<(usize, &str)> {
    let mut start = 0;
    text.split_inclusive('\n')
        .map(|line| {
            let entry = (start, line.trim_end_matches(['\n', '\r']));
            start += line.len();
            entry
        })
        .collect()
}

/// The 1-based line and column of byte `at`.
fn line_column(text: &str, at: usize) -> (usize, usize) {
    let before = &text[..at.min(text.len())];
    let line = before.matches('\n').count() + 1;
    let column = before.rsplit('\n').next().map_or(0, |last| last.chars().count()) + 1;
    (line, column)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn error(text: &str) -> String {
        describe(text, &text.parse::<toml::Table>().expect_err("invalid"))
    }

    #[test]
    fn syntax_errors_read_as_0_12_4_reports_them() {
        let cases = [
            ("version = 2\n[checks\n", "Unexpected end of line, expected ] (line 2, column 8)"),
            ("version = 2\nx = \n", "Unexpected end of line, expected a value (line 2, column 5)"),
            ("version = 2\nx = \"abc\n", "Unexpected end of line, expected \" or a character (line 2, column 9)"),
            ("version = 2\nx = \"abc", "Unexpected end of input, expected \" or a character (line 2, column 9)"),
            ("version = 2\nx = 'abc\n", "Unexpected end of line, expected ' (line 2, column 9)"),
            ("version = 2\nx = 1\nx = 2\n", "x previously defined at line 2, column 1 (line 3, column 1)"),
            ("version = 2\n[a]\n[a]\n", "a previously defined at line 2, column 1 (line 3, column 1)"),
            ("version = 2\n[[a]]\n[a]\n", "a previously defined at line 2, column 1 (line 3, column 1)"),
            ("version = 2\n[a]\nb = 1\n[a.b]\n", "a.b previously defined at line 3, column 1 (line 4, column 1)"),
            ("version = 2\na.b = 1\na.b = 2\n", "a.b previously defined at line 2, column 1 (line 3, column 1)"),
            ("version = 2\n[t]\nx = 1\n  x = 2\n", "x previously defined at line 3, column 1 (line 4, column 3)"),
            ("version = 2\nx = 1 2\n", "Unexpected '2', expected a newline or end-of-input (line 2, column 7)"),
            ("version = 2\nx = [1 2]\n", "Unexpected '2', expected ], a comma, or a newline (line 2, column 8)"),
            ("version = 2\nx = [1, 2\n", "Unexpected end of input, expected ] or a comma; the array opened at line 2, column 5 is unclosed (line 3, column 1)"),
            ("version = 2\nx = [1, 2", "Unexpected end of input, expected ] or a comma (line 2, column 10)"),
            ("version = 2\nx = [\n", "Unexpected end of input, expected ] or a value; the array opened at line 2, column 5 is unclosed (line 3, column 1)"),
            ("version = 2\nx = [1,", "Unexpected end of input, expected ] or a value (line 2, column 8)"),
            ("version = 2\nx = { a = 1,\n", "Unexpected end of input, expected a key or }; the inline table opened at line 2, column 5 is unclosed (line 3, column 1)"),
            ("version = 2\nx = { a = 1\n", "Unexpected end of input, expected } or a comma; the inline table opened at line 2, column 5 is unclosed (line 3, column 1)"),
            ("version = 2\n= 1\n", "Unexpected '=', expected a key, a table key, a newline, or end-of-input (line 2, column 1)"),
            ("version = 2\nx = tru\n", "Unexpected 't', expected a value (line 2, column 5)"),
            ("version = 2\nx = abc\n", "Unexpected 'a', expected a value (line 2, column 5)"),
            ("version = 2\nx = \"a\" \"b\"\n", "Unexpected \", expected a newline or end-of-input (line 2, column 9)"),
            ("version = 2\nx = [1, 2]]\n", "Unexpected ']', expected a newline or end-of-input (line 2, column 11)"),
            ("version = 2\nx = 1__0\n", "Unexpected '__0', expected a newline or end-of-input (line 2, column 6)"),
            ("version = 2\nx = \"\\q\"\n", "Invalid escape sequence '\\q' (line 2, column 6)"),
            ("version = 2\nx = 99999999999999999999\n", "Integer is too large (line 2, column 5)"),
            ("version = 2\nx = 1979-13-01\n", "Invalid month (valid range 01..12) (line 2, column 10)"),
            ("version = 2\nx = 1979-01-32\n", "Invalid day (valid range 01..28/31) (line 2, column 13)"),
            ("version = 2\nx = 1979-01-01T25:00:00\n", "Invalid hour (valid range 00..23) (line 2, column 16)"),
            ("version = 2\nx = 0x\n", "Unexpected 'x', expected a newline or end-of-input (line 2, column 6)"),
            ("version = 2\nx = 0b2\n", "Unexpected 'b2', expected a newline or end-of-input (line 2, column 6)"),
            ("version = 2\nx = 1.\n", "Unexpected '.', expected a newline or end-of-input (line 2, column 6)"),
            ("version = 2\nx = .5\n", "Unexpected '.', expected a value (line 2, column 5)"),
            ("version = 2\nx = 1e\n", "Unexpected 'e', expected a newline or end-of-input (line 2, column 6)"),
            ("version = 2\nx = +\n", "Unexpected '+', expected a value (line 2, column 5)"),
            ("version = 2\nx = nan1\n", "Unexpected '1', expected a newline or end-of-input (line 2, column 8)"),
            ("version = 2\nx = 01\n", "Leading zeros are not allowed (line 2, column 5)"),
            ("version = 2\nx = \"\"\"abc\n", "Unexpected end of input, expected \"\"\" or a character (line 3, column 1)"),
            ("version = 2\nx = '''abc\n", "Unexpected end of input, expected ''' (line 3, column 1)"),
            ("version = 2\nx = \"a\\u12\"\n", "Invalid unicode escape sequence (line 2, column 7)"),
            ("version = 2\nx = 1979-01-01T00:61:00\n", "Invalid minutes (valid range 00..59) (line 2, column 19)"),
            ("version = 2\nx = 1979-01-01 00:00:61\n", "Invalid seconds (valid range 00..59) (line 2, column 22)"),
            ("version = 2\n[a.]\n", "Unexpected ']', expected a key (line 2, column 4)"),
            ("version = 2\n[]\n", "Empty table key (line 2, column 1)"),
            ("version = 2\na = { b = 1, b = 2 }\n", "b previously defined at line 2, column 7 (line 2, column 14)"),
            ("version = 2\nkey with space = 1\n", "Unexpected 'with', expected . or = (line 2, column 5)"),
            ("version = 2\n[[a]\n", "Unexpected ']', expected ]] or . (line 2, column 4)"),
            ("version = 2\nx = [1,,2]\n", "Unexpected ',', expected ], a value, or a newline (line 2, column 8)"),
            ("version = 2\nx = { a = 1 b = 2 }\n", "Unexpected 'b', expected }, a comma, or a newline (line 2, column 13)"),
            ("version = 2\nx = 1e+\n", "Unexpected 'e', expected a newline or end-of-input (line 2, column 6)"),
            ("version = 2\nx = { a = }\n", "Unexpected '}', expected a value (line 2, column 11)"),
            ("version = 2\nx = {a=1,b}\n", "Unexpected '}', expected . or = (line 2, column 11)"),
            ("version = 2\n\"a\" = 1\n\"a\" = 2\n", "a previously defined at line 2, column 1 (line 3, column 1)"),
            ("version = 2\nx.y = 1\n[x]\ny = 2\n", "x previously defined at line 2, column 1 (line 3, column 1)"),
            ("version = 2\nx = 'a\nb'\n", "Unexpected end of line, expected ' (line 2, column 7)"),
            ("version = 2\nx = \"a\nb\"\n", "Unexpected end of line, expected \" or a character (line 2, column 7)"),
            ("version = 2\nx = 1979-02-30\n", "Invalid date 'FEBRUARY 30' (line 2, column 13)"),
            ("version = 2\nx = 07:61:00\n", "Invalid minutes (valid range 00..59) (line 2, column 8)"),
            ("version = 2\nx = true false\n", "Unexpected 'false', expected a newline or end-of-input (line 2, column 10)"),
            ("version = 2\nx = [ { a = 1 } { b = 2 } ]\n", "Unexpected '{', expected ], a comma, or a newline (line 2, column 17)"),
            ("version = 2\nx = 1979-01-01T00:00:00+25:00\n", "Invalid zone offset hours (valid range -18..+18) (line 2, column 24)"),
            ("version = 2\nx = -0x1\n", "Unexpected 'x1', expected a newline or end-of-input (line 2, column 7)"),
            ("version = 2\n[a]]\n", "Unexpected ']]', expected ] or . (line 2, column 3)"),
            ("version = 2\nx == 1\n", "Unexpected '=', expected a value (line 2, column 4)"),
            ("version = 2\nx = [1, [2, 3]\n", "Unexpected end of input, expected ] or a comma; the array opened at line 2, column 5 is unclosed (line 3, column 1)"),
            ("version = 2\nx = { a = [1, }\n", "Unexpected '}', expected ], a value, or a newline (line 2, column 15)"),
            ("version = 2\na.b = 1\na.b.c = 2\n", "a.b is not a table (previously defined at line 2, column 1) (line 3, column 1)"),
            ("version = 2\nx = 1979-01-01T\n", "Unexpected end of line, expected a date/time (line 2, column 16)"),
            ("version = 2\nx = \"a\\\n", "Unexpected '\\\\', expected \" or a character (line 2, column 7)"),
            ("version = 2\nx = \"\\U0011FFFF\"\n", "Invalid unicode escape sequence (line 2, column 6)"),
            ("version = 2\nx = { a.b = 1, a.b = 2 }\n", "a.b previously defined at line 2, column 7 (line 2, column 16)"),
            ("version = 2\nx = 1 # c\ny\n", "Unexpected end of line, expected . or = (line 3, column 2)"),
            ("version = 2\n[a b]\n", "Unexpected 'b', expected ] (line 2, column 4)"),
            ("version = 2\nx = 1979-1-01\n", "Invalid month (valid range 01..12) (line 2, column 10)"),
            ("version = 2\nx = 1e400\n", "Float is too large (line 2, column 5)"),
            ("version = 2\nx\t= \"\u{7}\"\n", "Unexpected '\\u0007', expected \" or a character (line 2, column 6)"),
        ];
        for (text, expected) in cases {
            assert_eq!(error(text), expected, "{text:?}");
        }
    }
}
