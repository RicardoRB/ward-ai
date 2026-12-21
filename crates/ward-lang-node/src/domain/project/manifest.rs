//! A `package.json` read for the keys that the dead-code rules need, each with the line and column
//! where its key is written, so a finding can point into the manifest. The reader is a small JSON
//! parser: a file it cannot parse yields no manifest, so a rule that needs it reports nothing.

const HEX_DIGITS: usize = 4;
const HEX_RADIX: u32 = 16;
const LITERAL_TRUE: &str = "true";
const LITERAL_FALSE: &str = "false";
const LITERAL_NULL: &str = "null";
const WORDS: [&str; 3] = [LITERAL_TRUE, LITERAL_FALSE, LITERAL_NULL];
const NUMBER_CHARS: &str = "+-.0123456789eE";
const QUOTE: char = '"';
const BACKSLASH: char = '\\';

/// One member of an object: its key, where the key is written, and its value.
#[derive(Debug, Clone, PartialEq)]
pub struct Member {
    /// The key, decoded.
    pub key: String,
    /// The 1-based line of the key's opening quote.
    pub line: usize,
    /// The 1-based column of the key's opening quote.
    pub column: usize,
    /// The value.
    pub value: Value,
}

/// A JSON value, with the members of objects kept in the order the file writes them.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// A string value.
    Text(String),
    /// An array value.
    Array(Vec<Value>),
    /// An object value.
    Object(Vec<Member>),
    /// A boolean value.
    Bool(bool),
    /// A number or null, which no dead-code rule reads.
    Other,
}

impl Value {
    /// The text values of the value, at any depth: a string, or the strings inside an object or
    /// array.
    #[must_use]
    pub fn text_leaves(&self) -> Vec<String> {
        match self {
            Self::Text(text) => vec![text.clone()],
            Self::Array(items) => items.iter().flat_map(Self::text_leaves).collect(),
            Self::Object(members) => members.iter().flat_map(|m| m.value.text_leaves()).collect(),
            Self::Bool(_) | Self::Other => Vec::new(),
        }
    }
}

/// A parsed manifest: its top-level object.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeManifest {
    root: Vec<Member>,
}

impl NodeManifest {
    /// `text` parsed as a manifest, or none when it is not a JSON object.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut parser = Parser {
            cursor: Cursor::new(text),
        };
        match parser.document() {
            Ok(Value::Object(root)) => Some(Self { root }),
            _ => None,
        }
    }

    /// The top-level member named `key`.
    #[must_use]
    pub fn member(&self, key: &str) -> Option<&Member> {
        self.root.iter().find(|member| member.key == key)
    }

    /// The text of the top-level string named `key`.
    #[must_use]
    pub fn text(&self, key: &str) -> Option<&str> {
        match &self.member(key)?.value {
            Value::Text(text) => Some(text),
            _ => None,
        }
    }

    /// The entries of the object named `key`, each with the position of its key; empty for an
    /// absent key or a value that is not an object.
    #[must_use]
    pub fn entries(&self, key: &str) -> &[Member] {
        match self.member(key).map(|member| &member.value) {
            Some(Value::Object(members)) => members,
            _ => &[],
        }
    }

    /// The strings held by the array named `key`.
    #[must_use]
    pub fn strings(&self, key: &str) -> Vec<String> {
        let Some(Value::Array(items)) = self.member(key).map(|member| &member.value) else {
            return Vec::new();
        };
        items
            .iter()
            .filter_map(|item| match item {
                Value::Text(text) => Some(text.clone()),
                _ => None,
            })
            .collect()
    }
}

/// Why a document does not parse; the reader only needs to know that it does not.
#[derive(Debug)]
struct Malformed;

type Read<T> = Result<T, Malformed>;

/// The character reader of one document: where it is, and the reads that move it.
struct Cursor {
    text: Vec<char>,
    at: usize,
}

impl Cursor {
    fn new(text: &str) -> Self {
        Self {
            text: text.chars().collect(),
            at: 0,
        }
    }

    const fn at_end(&self) -> bool {
        self.at >= self.text.len()
    }

    fn peek(&self) -> char {
        self.text[self.at]
    }

    fn skip_space(&mut self) {
        while !self.at_end() && self.peek().is_whitespace() {
            self.at += 1;
        }
    }

    fn eat(&mut self, c: char) -> bool {
        if !self.at_end() && self.peek() == c {
            self.at += 1;
            return true;
        }
        false
    }

    fn expect(&mut self, c: char) -> Read<()> {
        self.skip_space();
        if self.eat(c) { Ok(()) } else { Err(Malformed) }
    }

    fn starts_with(&self, word: &str) -> bool {
        (self.at..)
            .zip(word.chars())
            .all(|(i, c)| self.text.get(i) == Some(&c))
    }

    /// The 1-based line and column of the next character.
    fn position(&self) -> (usize, usize) {
        let mut line = 1;
        let mut line_start = 0;
        for (i, c) in self.text[..self.at].iter().enumerate() {
            if *c == '\n' {
                line += 1;
                line_start = i + 1;
            }
        }
        (line, self.at - line_start + 1)
    }
}

/// Reading strings.
impl Cursor {
    /// Reads a quoted string, decoding its escapes.
    fn string(&mut self) -> Read<String> {
        self.expect(QUOTE)?;
        let mut out = String::new();
        while !self.at_end() {
            let c = self.peek();
            self.at += 1;
            if c == QUOTE {
                return Ok(out);
            }
            out.push(if c == BACKSLASH { self.escaped()? } else { c });
        }
        Err(Malformed)
    }

    /// Reads the character after a backslash.
    fn escaped(&mut self) -> Read<char> {
        if self.at_end() {
            return Err(Malformed);
        }
        let c = self.peek();
        self.at += 1;
        match c {
            'u' => self.hex(),
            'n' => Ok('\n'),
            't' => Ok('\t'),
            'r' => Ok('\r'),
            'b' => Ok('\u{8}'),
            'f' => Ok('\u{c}'),
            '"' | '\\' | '/' => Ok(c),
            _ => Err(Malformed),
        }
    }

    /// A `\u` escape; a lone surrogate, which no Rust string holds, reads as the replacement
    /// character.
    fn hex(&mut self) -> Read<char> {
        if self.at + HEX_DIGITS > self.text.len() {
            return Err(Malformed);
        }
        let digits: String = self.text[self.at..self.at + HEX_DIGITS].iter().collect();
        let code = u32::from_str_radix(&digits, HEX_RADIX).map_err(|_| Malformed)?;
        self.at += HEX_DIGITS;
        Ok(char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER))
    }

    /// Reads `true`, `false`, `null`, or a number.
    fn literal(&mut self) -> Read<Value> {
        if let Some(word) = WORDS.iter().find(|word| self.starts_with(word)) {
            self.at += word.len();
            return Ok(literal_value(word));
        }
        let start = self.at;
        while !self.at_end() && NUMBER_CHARS.contains(self.peek()) {
            self.at += 1;
        }
        if self.at == start {
            return Err(Malformed);
        }
        Ok(Value::Other)
    }
}

fn literal_value(word: &str) -> Value {
    if word == LITERAL_NULL {
        Value::Other
    } else {
        Value::Bool(word == LITERAL_TRUE)
    }
}

/// A recursive-descent reader over one document.
struct Parser {
    cursor: Cursor,
}

impl Parser {
    /// Reads the whole document: one value, then nothing but space.
    fn document(&mut self) -> Read<Value> {
        let value = self.value()?;
        self.cursor.skip_space();
        if self.cursor.at_end() {
            Ok(value)
        } else {
            Err(Malformed)
        }
    }

    fn value(&mut self) -> Read<Value> {
        self.cursor.skip_space();
        if self.cursor.at_end() {
            return Err(Malformed);
        }
        match self.cursor.peek() {
            '{' => self.object(),
            '[' => self.array(),
            '"' => Ok(Value::Text(self.cursor.string()?)),
            _ => self.cursor.literal(),
        }
    }

    fn object(&mut self) -> Read<Value> {
        self.cursor.eat('{');
        let mut members = Vec::new();
        self.cursor.skip_space();
        if !self.cursor.eat('}') {
            loop {
                members.push(self.member()?);
                self.cursor.skip_space();
                if !self.cursor.eat(',') {
                    break;
                }
            }
            self.cursor.expect('}')?;
        }
        Ok(Value::Object(members))
    }

    fn member(&mut self) -> Read<Member> {
        self.cursor.skip_space();
        let (line, column) = self.cursor.position();
        let key = self.cursor.string()?;
        self.cursor.expect(':')?;
        let value = self.value()?;
        Ok(Member {
            key,
            line,
            column,
            value,
        })
    }

    fn array(&mut self) -> Read<Value> {
        self.cursor.eat('[');
        let mut items = Vec::new();
        self.cursor.skip_space();
        if !self.cursor.eat(']') {
            loop {
                items.push(self.value()?);
                self.cursor.skip_space();
                if !self.cursor.eat(',') {
                    break;
                }
            }
            self.cursor.expect(']')?;
        }
        Ok(Value::Array(items))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn members_keep_their_order_and_the_position_of_their_key() {
        let text = "{\n  \"name\": \"app\",\n  \"dependencies\": {\n    \"a\": \"1\", \"b\\u0041\": \"2\"\n  },\n  \"files\": [\"x\", 1, null, true]\n}";
        let manifest = NodeManifest::parse(text).expect("parses");
        assert_eq!(manifest.text("name"), Some("app"));
        let entries = manifest.entries("dependencies");
        let keys: Vec<_> = entries
            .iter()
            .map(|m| (m.key.as_str(), m.line, m.column))
            .collect();
        assert_eq!(keys, [("a", 4, 5), ("bA", 4, 15)]);
        assert_eq!(manifest.strings("files"), ["x"]);
        assert!(manifest.entries("name").is_empty());
        assert_eq!(
            manifest.member("name").map(|m| (m.line, m.column)),
            Some((2, 3))
        );
    }

    #[test]
    fn a_document_that_is_not_an_object_or_not_json_is_no_manifest() {
        assert!(NodeManifest::parse("[1]").is_none());
        assert!(NodeManifest::parse("{\"a\": }").is_none());
        assert!(NodeManifest::parse("{\"a\": 1} x").is_none());
        assert!(NodeManifest::parse("{\"a\": \"\\q\"}").is_none());
        assert!(NodeManifest::parse("{\"a\": \"open").is_none());
        assert!(NodeManifest::parse("").is_none());
        assert!(NodeManifest::parse("{}").is_some());
    }

    #[test]
    fn text_leaves_reads_strings_at_any_depth() {
        let manifest = NodeManifest::parse(
            r#"{"exports": {".": {"import": "./a.js"}, "b": ["./b.js", false]}}"#,
        )
        .expect("parses");
        let leaves = manifest.member("exports").map(|m| m.value.text_leaves());
        assert_eq!(leaves, Some(vec!["./a.js".to_owned(), "./b.js".to_owned()]));
    }
}
