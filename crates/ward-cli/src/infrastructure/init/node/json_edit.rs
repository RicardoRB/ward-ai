//! Adds members to a top-level object of a `package.json` without re-serializing it, so every byte
//! outside the inserted members stays as it was. Comments are blanked out before the scan.

use std::collections::HashMap;

const MALFORMED: &str = "Ward cannot edit this JSON file: its layout cannot be located. Format it as a multi-line JSON object, then run init again.";
const ONE_LINE: &str = "Ward cannot edit this JSON file: an object is written on one line. Put each entry on its own line, then run init again.";
const DEFAULT_INDENT: &str = "  ";

/// Returns `content` with `members` (name to raw JSON value) appended to the top-level object
/// `key`, which is created as the root's last member when absent.
pub fn add_members(content: &str, key: &str, members: &[(String, String)]) -> Result<String, String> {
    let layout = Layout::of(&mask(content)?)?;
    let newline = if content.contains("\r\n") { "\r\n" } else { "\n" };
    let unit = layout.indent.as_deref().unwrap_or(DEFAULT_INDENT);
    match layout.objects.get(key) {
        Some(&(open, close)) => {
            let indent = entry_indent(content, open, close, unit)?;
            Ok(insert_last(content, open, close, &lines(members, &indent, newline), newline))
        }
        None => {
            let object = format!("{}: {{{newline}{}{newline}{unit}}}", quoted(key), lines(members, &format!("{unit}{unit}"), newline));
            Ok(insert_last(content, layout.root_open, layout.root_close, &format!("{unit}{object}"), newline))
        }
    }
}

/// `value` as a JSON string literal.
pub fn quoted(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

fn lines(members: &[(String, String)], indent: &str, newline: &str) -> String {
    members.iter().map(|(name, value)| format!("{indent}{}: {value}", quoted(name))).collect::<Vec<_>>().join(&format!(",{newline}"))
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
    let newline = content[open..].find('\n').map(|offset| open + offset).filter(|&newline| newline <= close).ok_or_else(|| ONE_LINE.to_owned())?;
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
        let (mut depth, mut position) = (0usize, 0usize);
        let (mut root_open, mut root_close) = (None, None);
        let (mut pending, mut open_key): (Option<String>, Option<(String, usize)>) = (None, None);
        let mut layout = Layout { root_open: 0, root_close: 0, objects: HashMap::new(), indent: None };
        while position < masked.len() && root_close.is_none() {
            let next = masked[position];
            match next {
                b'"' => {
                    let start = position + 1;
                    position = start;
                    while position < masked.len() && masked[position] != b'"' {
                        position += if masked[position] == b'\\' { 2 } else { 1 };
                    }
                    let value = String::from_utf8_lossy(&masked[start..position.min(masked.len())]).into_owned();
                    position += 1;
                    let colon = masked[position.min(masked.len())..].iter().find(|byte| !byte.is_ascii_whitespace()) == Some(&b':');
                    pending = (depth == 1 && colon).then_some(value);
                    continue;
                }
                b'{' | b'[' => {
                    if depth == 0 && next == b'{' && root_open.is_none() {
                        root_open = Some(position);
                    }
                    if depth == 1 && next == b'{' {
                        open_key = pending.take().map(|key| (key, position)).or(open_key);
                    }
                    pending = None;
                    depth += 1;
                }
                b'}' | b']' => {
                    depth = depth.saturating_sub(1);
                    if let Some((key, at)) = open_key.take_if(|_| next == b'}' && depth == 1) {
                        layout.objects.entry(key).or_insert((at, position));
                    }
                    if next == b'}' && depth == 0 {
                        root_close = Some(position);
                    }
                }
                b'\n' if depth == 1 && layout.indent.is_none() => layout.indent = leading_whitespace(masked, position + 1),
                b',' | b':' => {}
                other if !other.is_ascii_whitespace() => pending = None,
                _ => {}
            }
            position += 1;
        }
        match (root_open, root_close) {
            (Some(open), Some(close)) if masked[open..close].contains(&b'\n') => Ok(Layout { root_open: open, root_close: close, ..layout }),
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
    fn members_go_after_the_last_entry_with_its_indent() {
        let text = "{\n    \"name\": \"a\",\n    // dev tools\n    \"devDependencies\": {\n        \"x\": \"1\"\n    }\n}\n";
        assert_eq!(add_members(text, "devDependencies", &[pair("vitest", "4.0.18")]), Ok("{\n    \"name\": \"a\",\n    // dev tools\n    \"devDependencies\": {\n        \"x\": \"1\",\n        \"vitest\": \"4.0.18\"\n    }\n}\n".to_owned()));
        assert_eq!(add_members("{\n  \"name\": \"a\"\n}\n", "devDependencies", &[pair("a", "1"), pair("b", "2")]), Ok("{\n  \"name\": \"a\",\n  \"devDependencies\": {\n    \"a\": \"1\",\n    \"b\": \"2\"\n  }\n}\n".to_owned()));
        assert_eq!(add_members("{\"a\": {\"b\": 1}}", "a", &[pair("c", "2")]), Err(MALFORMED.to_owned()));
        assert_eq!(add_members("{\n  \"a\": {\"b\": 1}\n}", "a", &[pair("c", "2")]), Err(ONE_LINE.to_owned()));
    }
}
