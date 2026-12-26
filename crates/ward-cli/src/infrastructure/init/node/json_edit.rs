//! Adds members to a top-level object of a `package.json` without re-serializing it, so every byte
//! outside the inserted members stays as it was. Comments are blanked out before the scan.

use std::collections::HashMap;

/// The byte offsets of a value's first and last character.
type Span = (usize, usize);

const MALFORMED: &str = "its layout cannot be located: the top level is not a JSON object";
const DEFAULT_INDENT: &str = "  ";

/// Returns `content` with `members` (name to raw JSON value) appended to the top-level object
/// `key`, which is created as the root's last member when absent.
pub fn add_members(content: &str, key: &str, members: &[(String, String)]) -> Result<String, String> {
    let layout = Layout::of(&mask(content)?)?;
    let newline = if content.contains("\r\n") { "\r\n" } else { "\n" };
    let unit = layout.indent.as_deref().unwrap_or(DEFAULT_INDENT);
    match layout.objects.get(key) {
        Some(&(open, close)) if is_inline(content, open, close) && !content[open + 1..close].trim().is_empty() => Ok(insert_inline(content, open, close, &inline(members))),
        Some(&(open, close)) => {
            let indent = entry_indent(content, open, close, unit)?;
            Ok(insert_last(content, open, close, &lines(members, &indent, newline), newline))
        }
        None if is_inline(content, layout.root_open, layout.root_close) => {
            let object = format!("{}:{{{}}}", quoted(key), inline(members));
            Ok(insert_inline(content, layout.root_open, layout.root_close, &object))
        }
        None => {
            let object = format!("{}: {{{newline}{}{newline}{unit}}}", quoted(key), lines(members, &format!("{unit}{unit}"), newline));
            Ok(insert_last(content, layout.root_open, layout.root_close, &format!("{unit}{object}"), newline))
        }
    }
}

/// The names of the members of the top-level object `key`, in file order; none without it.
pub fn names(content: &str, key: &str) -> Result<Vec<String>, String> {
    let masked = mask(content)?;
    match Layout::of(&masked)?.objects.get(key) {
        Some(&object) => Ok(members(&masked, object)?.into_iter().map(|(name, _)| name).collect()),
        None => Ok(Vec::new()),
    }
}

/// The text of the string member `name` of the top-level object `key`, quotes included.
pub fn string_text(content: &str, key: &str, name: &str) -> Result<Option<String>, String> {
    Ok(string_value(&mask(content)?, key, name)?.map(|(open, close)| content[open..=close].to_owned()))
}

/// Returns `content` with the `scripts` entry `name` set to `command`: an existing string value
/// is replaced, and a missing entry is appended.
pub fn with_script(content: &str, name: &str, command: &str) -> Result<String, String> {
    match string_value(&mask(content)?, "scripts", name)? {
        Some((open, close)) => Ok(format!("{}{}{}", &content[..open], quoted(command), &content[close + 1..])),
        None => add_members(content, "scripts", &[(name.to_owned(), quoted(command))]),
    }
}

fn string_value(masked: &[u8], key: &str, name: &str) -> Result<Option<(usize, usize)>, String> {
    let Some(&object) = Layout::of(masked)?.objects.get(key) else { return Ok(None) };
    Ok(members(masked, object)?.into_iter().find(|(member, (open, _))| member == name && masked[*open] == b'"').map(|(_, span)| span))
}

/// The members of an object, as their names and the spans of their values.
fn members(masked: &[u8], (open, close): (usize, usize)) -> Result<Vec<(String, Span)>, String> {
    let skip = |from: usize, separators: bool| from + masked[from..].iter().take_while(|byte| byte.is_ascii_whitespace() || separators && **byte == b',').count();
    let mut found = Vec::new();
    let mut position = skip(open + 1, true).min(close);
    while position < close {
        let name_end = string_end(masked, position)?;
        let name = String::from_utf8_lossy(&masked[position + 1..name_end]).into_owned();
        let colon = skip(name_end + 1, false);
        if masked.get(colon) != Some(&b':') {
            return Err(MALFORMED.to_owned());
        }
        let value = skip(colon + 1, false);
        let value_end = value_end(masked, value)?;
        found.push((name, (value, value_end)));
        position = skip(value_end + 1, true).min(close);
    }
    Ok(found)
}

fn value_end(masked: &[u8], start: usize) -> Result<usize, String> {
    match masked.get(start) {
        Some(b'"') => string_end(masked, start),
        Some(b'{' | b'[') => {
            let mut depth = 0_usize;
            let mut index = start;
            while index < masked.len() {
                match masked[index] {
                    b'"' => index = string_end(masked, index)?,
                    b'{' | b'[' => depth += 1,
                    b'}' | b']' => {
                        depth -= 1;
                        if depth == 0 {
                            return Ok(index);
                        }
                    }
                    _ => {}
                }
                index += 1;
            }
            Err(MALFORMED.to_owned())
        }
        Some(_) => Ok(start + masked[start + 1..].iter().take_while(|byte| !matches!(byte, b',' | b'}' | b']') && !byte.is_ascii_whitespace()).count()),
        None => Err(MALFORMED.to_owned()),
    }
}

/// `value` as a JSON string literal.
pub fn quoted(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

fn lines(members: &[(String, String)], indent: &str, newline: &str) -> String {
    members.iter().map(|(name, value)| format!("{indent}{}: {value}", quoted(name))).collect::<Vec<_>>().join(&format!(",{newline}"))
}

/// An object written without a line break, which is edited in place on its own line.
fn is_inline(content: &str, open: usize, close: usize) -> bool {
    !content[open..=close].contains('\n')
}

fn inline(members: &[(String, String)]) -> String {
    members.iter().map(|(name, value)| format!("{}:{value}", quoted(name))).collect::<Vec<_>>().join(",")
}

fn insert_inline(content: &str, open: usize, close: usize, text: &str) -> String {
    let last = content[open + 1..close].trim_end().len() + open + 1;
    let comma = if content[open + 1..last].trim().is_empty() { "" } else { "," };
    format!("{}{comma}{text}{}", &content[..last], &content[last..])
}

fn insert_last(content: &str, open: usize, close: usize, text: &str, newline: &str) -> String {
    let bytes = content.as_bytes();
    let mut last = close - 1;
    while last > open && bytes[last].is_ascii_whitespace() {
        last -= 1;
    }
    let comma = if last == open { "" } else { "," };
    format!("{}{comma}{newline}{text}{newline}{}{}", &content[..=last], indent_of_line(content, open), &content[close..])
}

/// The indentation of the object's existing entries, or one level deeper than its line when empty.
fn entry_indent(content: &str, open: usize, close: usize, unit: &str) -> Result<String, String> {
    if content[open + 1..close].trim().is_empty() {
        return Ok(format!("{}{unit}", indent_of_line(content, open)));
    }
    let newline = open + content[open..].find('\n').unwrap_or(0);
    let start = newline + 1;
    let end = start + content[start..close].bytes().take_while(|byte| *byte == b' ' || *byte == b'\t').count();
    Ok(content[start..end].to_owned())
}

fn indent_of_line(content: &str, index: usize) -> &str {
    let start = content[..index].rfind('\n').map_or(0, |newline| newline + 1);
    let length = content[start..index].bytes().take_while(|byte| *byte == b' ' || *byte == b'\t').count();
    &content[start..start + length]
}

fn string_end(bytes: &[u8], start: usize) -> Result<usize, String> {
    let mut end = start + 1;
    while end < bytes.len() && bytes[end] != b'"' {
        end += if bytes[end] == b'\\' { 2 } else { 1 };
    }
    if end >= bytes.len() {
        return Err(MALFORMED.to_owned());
    }
    Ok(end)
}

/// `content` with its comments blanked to spaces, newlines kept, so offsets stay the same.
fn mask(content: &str) -> Result<Vec<u8>, String> {
    let bytes = content.as_bytes();
    let mut masked = bytes.to_vec();
    let mut index = 0;
    while index < bytes.len() {
        let rest = &bytes[index..];
        let end = if bytes[index] == b'"' {
            index = string_end(bytes, index)? + 1;
            continue;
        } else if rest.starts_with(b"//") {
            rest.iter().position(|byte| *byte == b'\n').map_or(bytes.len(), |offset| index + offset)
        } else if rest.starts_with(b"/*") {
            rest[2..].windows(2).position(|pair| pair == b"*/").map_or(bytes.len(), |offset| index + 2 + offset + 2)
        } else {
            index += 1;
            continue;
        };
        masked[index..end].iter_mut().filter(|byte| **byte != b'\n').for_each(|byte| *byte = b' ');
        index = end;
    }
    serde_json::from_slice::<serde_json::Value>(&masked).map_err(|error| format!("it is not valid JSON: {error}"))?;
    Ok(masked)
}

/// Where the root object and its object-valued members open and close, and its indent unit.
struct Layout {
    root_open: usize,
    root_close: usize,
    objects: HashMap<String, (usize, usize)>,
    indent: Option<String>,
}

impl Layout {
    fn of(masked: &[u8]) -> Result<Layout, String> {
        let mut scan = Scan::default();
        while scan.position < masked.len() && scan.root_close.is_none() {
            let next = masked[scan.position];
            match next {
                b'"' => {
                    scan.string(masked);
                    continue;
                }
                b'{' | b'[' => scan.open(next),
                b'}' | b']' => scan.close(next),
                b'\n' if scan.depth == 1 && scan.indent.is_none() => scan.indent = leading_whitespace(masked, scan.position + 1),
                b',' | b':' => {}
                other if !other.is_ascii_whitespace() => scan.pending = None,
                _ => {}
            }
            scan.position += 1;
        }
        scan.into_layout()
    }
}

/// The state of the scan that reads a [`Layout`]: where it is, the brackets it has seen and the key
/// that may name the object that opens next.
#[derive(Default)]
struct Scan {
    depth: usize,
    position: usize,
    root_open: Option<usize>,
    root_close: Option<usize>,
    pending: Option<String>,
    open_key: Option<(String, usize)>,
    objects: HashMap<String, (usize, usize)>,
    indent: Option<String>,
}

impl Scan {
    /// Reads the string at the position; a string at depth 1 followed by a colon is a member name.
    fn string(&mut self, masked: &[u8]) {
        let start = self.position + 1;
        self.position = start;
        while self.position < masked.len() && masked[self.position] != b'"' {
            self.position += if masked[self.position] == b'\\' { 2 } else { 1 };
        }
        let value = String::from_utf8_lossy(&masked[start..self.position.min(masked.len())]).into_owned();
        self.position += 1;
        let colon = masked[self.position.min(masked.len())..].iter().find(|byte| !byte.is_ascii_whitespace()) == Some(&b':');
        self.pending = (self.depth == 1 && colon).then_some(value);
    }

    fn open(&mut self, next: u8) {
        if self.depth == 0 && next == b'{' && self.root_open.is_none() {
            self.root_open = Some(self.position);
        }
        if self.depth == 1 && next == b'{' {
            self.open_key = self.pending.take().map(|key| (key, self.position)).or(self.open_key.take());
        }
        self.pending = None;
        self.depth += 1;
    }

    fn close(&mut self, next: u8) {
        self.depth = self.depth.saturating_sub(1);
        let closing_object = next == b'}' && self.depth == 1;
        if let Some((key, at)) = self.open_key.take_if(|_| closing_object) {
            self.objects.entry(key).or_insert((at, self.position));
        }
        if next == b'}' && self.depth == 0 {
            self.root_close = Some(self.position);
        }
    }

    fn into_layout(self) -> Result<Layout, String> {
        match (self.root_open, self.root_close) {
            (Some(open), Some(close)) => Ok(Layout { root_open: open, root_close: close, objects: self.objects, indent: self.indent }),
            _ => Err(MALFORMED.to_owned()),
        }
    }
}

fn leading_whitespace(masked: &[u8], from: usize) -> Option<String> {
    let end = from + masked[from.min(masked.len())..].iter().take_while(|byte| **byte == b' ' || **byte == b'\t').count();
    (end > from && masked.get(end) == Some(&b'"')).then(|| String::from_utf8_lossy(&masked[from..end]).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(name: &str, value: &str) -> (String, String) {
        (name.to_owned(), quoted(value))
    }

    #[test]
    fn scripts_are_replaced_in_place_or_appended() {
        let text = "{\n  \"scripts\": {\n    \"test\": \"vitest\",\n    \"lint\": [1, {\"a\": 2}]\n  }\n}\n";
        assert_eq!(names(text, "scripts"), Ok(vec!["test".to_owned(), "lint".to_owned()]));
        assert_eq!(string_text(text, "scripts", "test"), Ok(Some("\"vitest\"".to_owned())));
        assert_eq!(with_script(text, "test", "vitest run"), Ok(text.replace("\"vitest\"", "\"vitest run\"")));
        assert_eq!(with_script("{\n  \"name\": \"a\"\n}\n", "test", "jest"), Ok("{\n  \"name\": \"a\",\n  \"scripts\": {\n    \"test\": \"jest\"\n  }\n}\n".to_owned()));
    }

    #[test]
    fn members_go_after_the_last_entry_with_its_indent() {
        let text = "{\n    \"name\": \"a\",\n    // dev tools\n    \"devDependencies\": {\n        \"x\": \"1\"\n    }\n}\n";
        assert_eq!(add_members(text, "devDependencies", &[pair("vitest", "4.0.18")]), Ok("{\n    \"name\": \"a\",\n    // dev tools\n    \"devDependencies\": {\n        \"x\": \"1\",\n        \"vitest\": \"4.0.18\"\n    }\n}\n".to_owned()));
        assert_eq!(add_members("{\n  \"name\": \"a\"\n}\n", "devDependencies", &[pair("a", "1"), pair("b", "2")]), Ok("{\n  \"name\": \"a\",\n  \"devDependencies\": {\n    \"a\": \"1\",\n    \"b\": \"2\"\n  }\n}\n".to_owned()));
        assert_eq!(add_members("{\"a\": {\"b\": 1}}", "a", &[pair("c", "2")]), Ok("{\"a\": {\"b\": 1,\"c\":\"2\"}}".to_owned()));
        assert_eq!(add_members("{\n  \"a\": {\"b\": 1}\n}", "a", &[pair("c", "2")]), Ok("{\n  \"a\": {\"b\": 1,\"c\":\"2\"}\n}".to_owned()));
        assert!(add_members("{", "a", &[pair("c", "2")]).is_err());
    }

    #[test]
    fn a_one_line_object_is_edited_in_place_and_a_second_run_changes_nothing() {
        let text = r#"{"name":"t","private":true,"devDependencies":{"typescript":"5.6.3"}}"#;
        let with_dev = add_members(text, "devDependencies", &[pair("vitest", "4")]).unwrap();
        assert_eq!(with_dev, r#"{"name":"t","private":true,"devDependencies":{"typescript":"5.6.3","vitest":"4"}}"#);
        let with_script = with_script(&with_dev, "test", "vitest").unwrap();
        assert_eq!(with_script, r#"{"name":"t","private":true,"devDependencies":{"typescript":"5.6.3","vitest":"4"},"scripts":{"test":"vitest"}}"#);
        assert_eq!(super::with_script(&with_script, "test", "vitest").unwrap(), with_script);
        assert_eq!(super::with_script(&with_script, "lint", "x").unwrap(), with_script.replace(r#""test":"vitest"}"#, r#""test":"vitest","lint":"x"}"#));
        assert_eq!(names(&with_script, "devDependencies"), Ok(vec!["typescript".to_owned(), "vitest".to_owned()]));
    }

    #[test]
    fn an_empty_one_line_object_receives_the_members() {
        assert_eq!(add_members("{}", "scripts", &[pair("a", "b")]), Ok(r#"{"scripts":{"a":"b"}}"#.to_owned()));
        assert_eq!(add_members(r#"{ "scripts": {} }"#, "scripts", &[pair("a", "b")]), Ok("{ \"scripts\": {\n  \"a\": \"b\"\n} }".to_owned()));
        assert_eq!(add_members(r#"{"name":"t" }"#, "scripts", &[pair("a", "b")]), Ok(r#"{"name":"t","scripts":{"a":"b"} }"#.to_owned()));
    }
}

#[cfg(test)]
mod invalid_json_tests {
    use super::*;

    #[test]
    fn invalid_json_is_refused_with_the_position_of_the_error() {
        let error = add_members("{\"name\":\"t\",,}", "scripts", &[]).unwrap_err();
        assert!(error.contains("line 1 column 13"), "{error}");
        assert!(with_script("{\n  \"a\": 1,\n  \"b\" 2\n}", "t", "x").unwrap_err().contains("line 3"));
    }
}
