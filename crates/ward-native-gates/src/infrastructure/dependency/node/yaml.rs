//! The YAML that package managers write in their lockfiles: nested block mappings and sequences,
//! flow `{}`/`[]` values and plain or quoted scalars. Anything else is "a shape the reader does
//! not know", never a guess. Values are `serde_json::Value`: objects, arrays and strings.

use serde_json::{Map, Value};

const SEQUENCE_ITEM: &str = "- ";

fn shape(line: usize) -> String {
    format!("line {line} has a shape the reader does not know")
}

pub fn text(value: Option<&Value>) -> &str {
    value.and_then(Value::as_str).unwrap_or("")
}

pub fn map(value: Option<&Value>) -> Map<String, Value> {
    value.and_then(Value::as_object).cloned().unwrap_or_default()
}

pub fn quoted(text: &str) -> bool {
    text.starts_with('\'') || text.starts_with('"')
}

/// The index of the quote that closes the one at `open`; `None` when it never closes.
pub fn closing_quote(text: &str, open: usize, quote: u8) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut index = open + 1;
    while index < bytes.len() {
        let current = bytes[index];
        if current == b'\\' && quote == b'"' {
            index += 2;
        } else if current == quote {
            if quote == b'\'' && bytes.get(index + 1) == Some(&b'\'') {
                index += 2;
            } else {
                return Some(index);
            }
        } else {
            index += 1;
        }
    }
    None
}

fn is_separator(content: &str, index: usize) -> bool {
    let bytes = content.as_bytes();
    bytes[index] == b':' && bytes.get(index + 1).is_none_or(|next| *next == b' ')
}

/// The index of the `:` that ends a mapping key.
pub fn key_end(content: &str) -> Option<usize> {
    let is_quoted = quoted(content);
    let from = if is_quoted { closing_quote(content, 0, content.as_bytes()[0])? + 1 } else { 0 };
    for index in from..content.len() {
        if is_separator(content, index) {
            return Some(index);
        }
        if is_quoted {
            break;
        }
    }
    None
}

pub fn unquote(text: &str) -> String {
    if text.len() >= 2 && text.starts_with('\'') && text.ends_with('\'') {
        return text[1..text.len() - 1].replace("''", "'");
    }
    if text.len() >= 2 && text.starts_with('"') && text.ends_with('"') {
        return text[1..text.len() - 1].replace("\\\"", "\"").replace("\\\\", "\\");
    }
    text.to_owned()
}

/// A scalar without its quotes or trailing comment.
pub fn plain(text: &str) -> String {
    if quoted(text) {
        let close = closing_quote(text, 0, text.as_bytes()[0]);
        return unquote(close.map_or(text, |index| &text[..=index]));
    }
    unquote(text.find(" #").map_or(text, |comment| text[..comment].trim()))
}

fn is_block_indicator(rest: &str) -> bool {
    let bytes = rest.as_bytes();
    let literal = matches!(bytes[0], b'|' | b'>') && rest[1..].chars().all(|c| c == '+' || c == '-') && rest.len() <= 2;
    let anchor = matches!(bytes[0], b'&' | b'*') && bytes.get(1).is_some_and(u8::is_ascii_alphabetic);
    literal || anchor
}

struct Parser<'a> {
    lines: Vec<&'a str>,
    position: usize,
}

pub fn parse(text: &str) -> Result<Map<String, Value>, String> {
    let mut parser = Parser { lines: text.lines().collect(), position: 0 };
    let mut root = Map::new();
    parser.skip_blank();
    // pnpm 10 may open the lockfile with the YAML document marker.
    if parser.lines.get(parser.position).is_some_and(|line| line.trim_end() == "---") {
        parser.position += 1;
        parser.skip_blank();
    }
    while parser.position < parser.lines.len() {
        if indent(parser.lines[parser.position])? != 0 {
            return Err(parser.unplaced());
        }
        parser.entry(&mut root, 0)?;
        parser.skip_blank();
    }
    Ok(root)
}

fn indent(line: &str) -> Result<usize, String> {
    let count = line.bytes().take_while(|byte| *byte == b' ').count();
    if line.as_bytes().get(count) == Some(&b'\t') {
        return Err("a line is indented with a tab".to_owned());
    }
    Ok(count)
}

impl Parser<'_> {
    fn unplaced(&self) -> String {
        shape(self.position + 1)
    }

    fn skip_blank(&mut self) {
        while self.position < self.lines.len() {
            let stripped = self.lines[self.position].trim();
            if !stripped.is_empty() && !stripped.starts_with('#') {
                return;
            }
            self.position += 1;
        }
    }

    fn entry(&mut self, target: &mut Map<String, Value>, indent: usize) -> Result<(), String> {
        let content = &self.lines[self.position][indent..];
        let key_end = key_end(content).ok_or_else(|| self.unplaced())?;
        let key = unquote(&content[..key_end]);
        let rest = content[key_end + 1..].trim();
        self.position += 1;
        if rest.is_empty() {
            let block = self.block(indent)?;
            target.insert(key, block);
        } else if is_block_indicator(rest) {
            return Err(shape(self.position));
        } else {
            target.insert(key, value(rest, self.position - 1)?);
        }
        Ok(())
    }

    fn block(&mut self, indent_of_key: usize) -> Result<Value, String> {
        self.skip_blank();
        if self.position >= self.lines.len() {
            return Ok(Value::String(String::new()));
        }
        let line = self.lines[self.position];
        let inner = indent(line)?;
        let same_level_sequence = inner == indent_of_key && line[indent_of_key..].starts_with(SEQUENCE_ITEM);
        if inner <= indent_of_key && !same_level_sequence {
            return Ok(Value::String(String::new()));
        }
        if line[inner..].starts_with(SEQUENCE_ITEM) { self.sequence(inner) } else { self.mapping(inner) }
    }

    fn mapping(&mut self, indent_of_block: usize) -> Result<Value, String> {
        let mut map = Map::new();
        loop {
            self.skip_blank();
            if self.position >= self.lines.len() || indent(self.lines[self.position])? != indent_of_block {
                break;
            }
            self.entry(&mut map, indent_of_block)?;
        }
        if self.position < self.lines.len() && indent(self.lines[self.position])? > indent_of_block {
            return Err(self.unplaced());
        }
        Ok(Value::Object(map))
    }

    fn sequence(&mut self, indent_of_block: usize) -> Result<Value, String> {
        let mut items = Vec::new();
        loop {
            self.skip_blank();
            if self.position >= self.lines.len() {
                break;
            }
            let line = self.lines[self.position];
            if indent(line)? != indent_of_block || !line[indent_of_block..].starts_with(SEQUENCE_ITEM) {
                break;
            }
            let item = line[indent_of_block + SEQUENCE_ITEM.len()..].trim();
            if key_end(item).is_some() && !quoted(item) {
                return Err(self.unplaced());
            }
            items.push(value(item, self.position)?);
            self.position += 1;
        }
        Ok(Value::Array(items))
    }
}

fn value(text: &str, zero_based_line: usize) -> Result<Value, String> {
    if text.starts_with('{') || text.starts_with('[') {
        return Flow { text: text.chars().collect(), line: zero_based_line, at: 0 }.parse();
    }
    Ok(Value::String(plain(text)))
}

struct Flow {
    text: Vec<char>,
    line: usize,
    at: usize,
}

impl Flow {
    fn fail(&self) -> String {
        shape(self.line + 1)
    }

    fn parse(mut self) -> Result<Value, String> {
        let value = self.element()?;
        self.skip_spaces();
        if self.at == self.text.len() { Ok(value) } else { Err(self.fail()) }
    }

    fn peek(&self) -> char {
        self.text.get(self.at).copied().unwrap_or('\0')
    }

    fn skip_spaces(&mut self) {
        while self.peek() == ' ' {
            self.at += 1;
        }
    }

    fn element(&mut self) -> Result<Value, String> {
        self.skip_spaces();
        if self.at >= self.text.len() {
            return Err(self.fail());
        }
        match self.peek() {
            '{' => self.object(),
            '[' => self.list(),
            _ => Ok(Value::String(unquote(&self.token(false)?))),
        }
    }

    fn closes(&mut self, close: char) -> bool {
        let closes = self.peek() == close;
        if closes {
            self.at += 1;
        }
        closes
    }

    fn separator(&mut self, close: char) -> Result<bool, String> {
        self.skip_spaces();
        let next = self.peek();
        self.at += 1;
        if next != close && next != ',' {
            return Err(self.fail());
        }
        Ok(next == ',')
    }

    fn object(&mut self) -> Result<Value, String> {
        let mut map = Map::new();
        self.at += 1;
        self.skip_spaces();
        if self.closes('}') {
            return Ok(Value::Object(map));
        }
        loop {
            let key = unquote(&self.token(true)?);
            self.skip_spaces();
            if self.peek() != ':' {
                return Err(self.fail());
            }
            self.at += 1;
            map.insert(key, self.element()?);
            if !self.separator('}')? {
                return Ok(Value::Object(map));
            }
        }
    }

    fn list(&mut self) -> Result<Value, String> {
        let mut list = Vec::new();
        self.at += 1;
        self.skip_spaces();
        if self.closes(']') {
            return Ok(Value::Array(list));
        }
        loop {
            list.push(self.element()?);
            if !self.separator(']')? {
                return Ok(Value::Array(list));
            }
        }
    }

    fn token(&mut self, key: bool) -> Result<String, String> {
        self.skip_spaces();
        let start = self.at;
        let first = self.peek();
        if first == '\'' || first == '"' {
            let joined: String = self.text.iter().collect();
            let byte_start: usize = self.text[..start].iter().map(|c| c.len_utf8()).sum();
            let close = closing_quote(&joined, byte_start, first as u8).ok_or_else(|| self.fail())?;
            self.at = joined[..=close].chars().count();
            return Ok(self.text[start..self.at].iter().collect());
        }
        while self.at < self.text.len() && !(matches!(self.peek(), ',' | '}' | ']') || key && self.peek() == ':') {
            self.at += 1;
        }
        Ok(self.text[start..self.at].iter().collect::<String>().trim().to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn parsed(text: &str) -> Value {
        Value::Object(parse(text).unwrap())
    }

    #[test]
    fn nested_mappings_sequences_and_scalars_are_read() {
        let text = "# c\nversion: '6.0'\n\npackages:\n  /a@1:\n    resolution: {integrity: sha, tarball: \"x\"}\n    dev: true # note\n  \"b@2\":\n    list:\n    - one\n    - 'two'\nempty:\nflow: [a, 'b', {c: d}]\n";
        assert_eq!(
            parsed(text),
            json!({"version": "6.0", "packages": {"/a@1": {"resolution": {"integrity": "sha", "tarball": "x"}, "dev": "true"}, "b@2": {"list": ["one", "two"]}}, "empty": "", "flow": ["a", "b", {"c": "d"}]})
        );
    }

    #[test]
    fn a_sequence_may_sit_at_the_indent_of_its_key() {
        assert_eq!(parsed("a:\n- x\n- y\nb: z\n"), json!({"a": ["x", "y"], "b": "z"}));
    }

    #[test]
    fn shapes_the_reader_does_not_know_are_errors() {
        let error = |text: &str| parse(text).unwrap_err();
        assert_eq!(error("  a: 1\n"), "line 1 has a shape the reader does not know");
        assert_eq!(error("a: |\n  x\n"), "line 1 has a shape the reader does not know");
        assert_eq!(error("a: &anchor\n"), "line 1 has a shape the reader does not know");
        assert_eq!(error("just text\n"), "line 1 has a shape the reader does not know");
        assert_eq!(error("a:\n  b: 1\n    c: 2\n"), "line 3 has a shape the reader does not know");
        assert_eq!(error("a:\n  - k: v\n"), "line 2 has a shape the reader does not know");
        assert_eq!(error("a: {b}\n"), "line 1 has a shape the reader does not know");
        assert_eq!(error("a: [x y\n"), "line 1 has a shape the reader does not know");
        assert_eq!(error("a: {b: 'c}\n"), "line 1 has a shape the reader does not know");
        assert_eq!(error("a: {} x\n"), "line 1 has a shape the reader does not know");
        assert_eq!(error("a: [\n"), "line 1 has a shape the reader does not know");
        assert_eq!(error("a:\n\tb: 1\n"), "a line is indented with a tab");
    }

    #[test]
    fn quoted_keys_and_scalars_keep_their_colons_and_quotes() {
        assert_eq!(parsed("'a: b': \"c \\\" d\"\n\"k\": 'it''s'\n"), json!({"a: b": "c \" d", "k": "it's"}));
        assert_eq!(key_end("'a: b': c"), Some(6));
        assert_eq!(key_end("'unclosed: x"), None);
        assert_eq!(key_end("a:b"), None);
        assert_eq!(plain("'x' # y"), "x");
        assert_eq!(plain("'open"), "'open");
        assert_eq!(plain("v # c"), "v");
        assert_eq!(unquote("\"a\\\\b\""), "a\\b");
    }

    #[test]
    fn a_leading_document_marker_is_read_as_without_it() {
        let text = "lockfileVersion: '9.0'\n\npackages:\n  a@1:\n    resolution: {integrity: sha}\n";
        assert_eq!(parsed(&format!("---\n{text}")), parsed(text));
        assert_eq!(parse("---\nlockfileVersion: '9.0'\njust text\n").unwrap_err(), "line 3 has a shape the reader does not know");
        assert_eq!(parse("a: 1\n---\n").unwrap_err(), "line 2 has a shape the reader does not know");
    }

    #[test]
    fn flow_values_with_unicode_and_empty_collections_parse() {
        assert_eq!(parsed("a: {}\nb: []\nc: ['é', {k: ü}]\n"), json!({"a": {}, "b": [], "c": ["é", {"k": "ü"}]}));
    }
}
