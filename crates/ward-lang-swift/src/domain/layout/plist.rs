//! The old-style property list of a `project.pbxproj`, as `OldStylePlist` parses it.

/// A value of the property list; a dictionary keeps its keys in file order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Value {
    Text(String),
    List(Vec<Value>),
    Dictionary(Vec<(String, Value)>),
}

impl Value {
    /// The entry `key` of a dictionary.
    pub(super) fn get(&self, key: &str) -> Option<&Self> {
        match self {
            Self::Dictionary(entries) => entries.iter().find(|(name, _)| name == key).map(|(_, value)| value),
            _ => None,
        }
    }

    /// The text of the entry `key`, empty when it is missing or not a text.
    pub(super) fn text(&self, key: &str) -> &str {
        match self.get(key) {
            Some(Self::Text(text)) => text,
            _ => "",
        }
    }

    /// The items of the list `key`, none when it is missing or not a list.
    pub(super) fn items(&self, key: &str) -> &[Self] {
        match self.get(key) {
            Some(Self::List(items)) => items,
            _ => &[],
        }
    }
}

/// The dictionary `text` holds, or where it stops being one.
pub(super) fn parse(text: &str) -> Result<Value, String> {
    let mut parser = Parser { text: text.as_bytes(), position: 0 };
    parser.dictionary()
}

struct Parser<'a> {
    text: &'a [u8],
    position: usize,
}

impl Parser<'_> {
    fn dictionary(&mut self) -> Result<Value, String> {
        self.consume(b'{')?;
        let mut entries = Vec::new();
        while self.peek()? != b'}' {
            let key = self.string()?;
            self.consume(b'=')?;
            entries.push((key, self.value()?));
            self.consume(b';')?;
        }
        self.consume(b'}')?;
        Ok(Value::Dictionary(entries))
    }

    fn list(&mut self) -> Result<Value, String> {
        self.consume(b'(')?;
        let mut items = Vec::new();
        while self.peek()? != b')' {
            items.push(self.value()?);
            if self.peek()? == b',' {
                self.position += 1;
            }
        }
        self.consume(b')')?;
        Ok(Value::List(items))
    }

    fn value(&mut self) -> Result<Value, String> {
        match self.peek()? {
            b'{' => self.dictionary(),
            b'(' => self.list(),
            _ => self.string().map(Value::Text),
        }
    }

    fn string(&mut self) -> Result<String, String> {
        self.skip_space()?;
        if self.text.get(self.position) == Some(&b'"') {
            return self.quoted();
        }
        let start = self.position;
        while self.text.get(self.position).is_some_and(|byte| byte.is_ascii_alphanumeric() || b"_$/:.-+".contains(byte) || !byte.is_ascii()) {
            self.position += 1;
        }
        if start == self.position {
            return Err(self.failure("a string"));
        }
        Ok(String::from_utf8_lossy(&self.text[start..self.position]).into_owned())
    }

    fn quoted(&mut self) -> Result<String, String> {
        let mut value = Vec::new();
        self.position += 1;
        while let Some(&byte) = self.text.get(self.position) {
            if byte == b'"' {
                break;
            }
            if byte == b'\\' && self.position + 1 < self.text.len() {
                self.position += 1;
            }
            value.push(self.text[self.position]);
            self.position += 1;
        }
        self.consume(b'"')?;
        Ok(String::from_utf8_lossy(&value).into_owned())
    }

    fn peek(&mut self) -> Result<u8, String> {
        self.skip_space()?;
        self.text.get(self.position).copied().ok_or_else(|| self.failure("more input"))
    }

    fn consume(&mut self, expected: u8) -> Result<(), String> {
        if self.peek()? != expected {
            return Err(self.failure(&format!("'{}'", char::from(expected))));
        }
        self.position += 1;
        Ok(())
    }

    fn skip_space(&mut self) -> Result<(), String> {
        while let Some(&byte) = self.text.get(self.position) {
            let rest = &self.text[self.position..];
            if byte.is_ascii_whitespace() {
                self.position += 1;
            } else if rest.starts_with(b"//") {
                self.position = rest.iter().position(|b| *b == b'\n').map_or(self.text.len(), |end| self.position + end + 1);
            } else if rest.starts_with(b"/*") {
                let end = rest.windows(2).position(|pair| pair == b"*/").ok_or_else(|| self.failure("the end of a comment"))?;
                self.position += end + 2;
            } else {
                break;
            }
        }
        Ok(())
    }

    fn failure(&self, expected: &str) -> String {
        format!("expected {expected} at offset {}", self.position)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dictionaries_lists_quoted_strings_and_comments_parse_and_a_broken_file_fails() {
        let root = parse("// !$*UTF8*$!\n{ a = (x, \"y \\\" z\", ); /* c */ b = { c = d; }; }").expect("plist");
        assert_eq!(root.items("a"), [Value::Text("x".to_owned()), Value::Text("y \" z".to_owned())]);
        assert_eq!(root.get("b").map(|b| b.text("c")), Some("d"));
        assert!(parse("{ a = ; }").is_err());
        assert!(parse("{ a = b; /* open").is_err());
    }
}
