//! A small reader of the XML in documentation comments: elements, attributes and text. It reads
//! only what the documentation rules need and reports a block that is not well formed.

/// The end of a CDATA section.
const CDATA_END: &str = "]]>";

/// The radix of hexadecimal digits.
const HEX_RADIX: u32 = 16;

/// One piece of content: text or an element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Content {
    Text(String),
    Element(Element),
}

/// An element with its attributes in source order and its content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Element {
    pub(super) name: String,
    pub(super) attributes: Vec<(String, String)>,
    pub(super) content: Vec<Content>,
}

impl Element {
    pub(super) fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes.iter().find(|(key, _)| key == name).map(|(_, value)| value.as_str())
    }

    /// The text of the element and of every element inside it.
    pub(super) fn text(&self) -> String {
        text_of(&self.content)
    }

    /// The text, where `<see langword="x"/>` reads as the keyword `x`.
    pub(super) fn text_with_keywords(&self) -> String {
        if let Some(word) = self.attribute("langword").filter(|_| self.content.is_empty()) {
            return word.to_owned();
        }
        self.content
            .iter()
            .map(|part| match part {
                Content::Text(text) => text.clone(),
                Content::Element(element) => element.text_with_keywords(),
            })
            .collect()
    }

    /// The attributes of every element inside this one, in source order.
    pub(super) fn nested_attributes(&self) -> Vec<&(String, String)> {
        let mut found = Vec::new();
        for part in &self.content {
            if let Content::Element(element) = part {
                found.extend(element.attributes.iter());
                found.extend(element.nested_attributes());
            }
        }
        found
    }

    /// The first character of the text of the element, or `None` when an element comes first.
    pub(super) fn first_character(&self) -> Option<char> {
        // Parsing merges adjacent text, so blank text is followed only by an element or the end: both give None.
        match self.content.first() {
            Some(Content::Text(text)) => text.trim_start().chars().next(),
            _ => None,
        }
    }

    /// Whether the element holds text other than blanks, or another element.
    pub(super) fn has_content(&self) -> bool {
        self.content.iter().any(|part| match part {
            Content::Text(text) => !text.trim().is_empty(),
            Content::Element(_) => true,
        })
    }
}

fn text_of(content: &[Content]) -> String {
    content
        .iter()
        .map(|part| match part {
            Content::Text(text) => text.clone(),
            Content::Element(element) => element.text(),
        })
        .collect()
}

/// Reads `source` as the content of a root element; `None` when it is not well formed.
pub(super) fn parse(source: &str) -> Option<Vec<Content>> {
    let mut reader = Reader { chars: source.chars().collect(), at: 0 };
    let content = reader.content(None)?;
    (reader.at == reader.chars.len()).then_some(content)
}

struct Reader {
    chars: Vec<char>,
    at: usize,
}

impl Reader {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn starts_with(&self, prefix: &str) -> bool {
        self.matches_at(self.at, prefix)
    }

    fn matches_at(&self, from: usize, needle: &str) -> bool {
        needle.chars().enumerate().all(|(offset, c)| self.chars.get(from + offset) == Some(&c))
    }

    fn find(&self, needle: &str) -> Option<usize> {
        (self.at..self.chars.len()).find(|&from| self.matches_at(from, needle))
    }

    fn skip_to(&mut self, end: &str) -> Option<()> {
        self.at = self.find(end)? + end.len();
        Some(())
    }

    fn name(&mut self) -> String {
        let start = self.at;
        while self.peek().is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | ':' | '-' | '.')) {
            self.at += 1;
        }
        self.chars[start..self.at].iter().collect()
    }

    fn blanks(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.at += 1;
        }
    }
}

/// Reading markup: content, entities, elements and their attributes.
impl Reader {
    /// Reads content until the end tag of `open`, or to the end of the input at the root.
    fn content(&mut self, open: Option<&str>) -> Option<Vec<Content>> {
        let mut parts = Vec::new();
        let mut text = String::new();
        loop {
            match self.peek() {
                None => return open.is_none().then(|| flush(parts, text)),
                Some('<') if self.starts_with("</") => {
                    return self.end_tag(open).map(|()| flush(parts, text));
                }
                Some('<') if self.starts_with("<!--") => self.skip_to("-->")?,
                Some('<') if self.starts_with("<![CDATA[") => {
                    self.at += "<![CDATA[".len();
                    let end = self.find(CDATA_END)?;
                    text.extend(&self.chars[self.at..end]);
                    self.at = end + CDATA_END.len();
                }
                Some('<') => {
                    parts.push(Content::Text(std::mem::take(&mut text)));
                    parts.push(Content::Element(self.element()?));
                }
                Some('&') => text.push(self.entity()?),
                Some(c) => {
                    text.push(c);
                    self.at += 1;
                }
            }
        }
    }

    fn end_tag(&mut self, open: Option<&str>) -> Option<()> {
        self.at += 2;
        let name = self.name();
        self.blanks();
        (self.peek() == Some('>') && open == Some(name.as_str())).then(|| self.at += 1)
    }

    fn entity(&mut self) -> Option<char> {
        let end = (self.at..self.chars.len()).find(|&i| self.chars[i] == ';')?;
        let body: String = self.chars[self.at + 1..end].iter().collect();
        let decoded = match body.as_str() {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            number => numeric(number)?,
        };
        self.at = end + 1;
        Some(decoded)
    }

    fn element(&mut self) -> Option<Element> {
        self.at += 1;
        let name = self.name();
        if name.is_empty() {
            return None;
        }
        let mut attributes = Vec::new();
        loop {
            self.blanks();
            match self.peek()? {
                '/' if self.starts_with("/>") => {
                    self.at += 2;
                    return Some(Element { name, attributes, content: Vec::new() });
                }
                '>' => {
                    self.at += 1;
                    let content = self.content(Some(&name))?;
                    return Some(Element { name, attributes, content });
                }
                _ => attributes.push(self.attribute()?),
            }
        }
    }

    fn attribute(&mut self) -> Option<(String, String)> {
        let key = self.name();
        self.blanks();
        if key.is_empty() || self.peek() != Some('=') {
            return None;
        }
        self.at += 1;
        self.blanks();
        let quote = self.peek().filter(|c| *c == '"' || *c == '\'')?;
        self.at += 1;
        let mut value = String::new();
        loop {
            match self.peek()? {
                c if c == quote => break,
                '<' => return None,
                '&' => value.push(self.entity()?),
                c => {
                    value.push(c);
                    self.at += 1;
                }
            }
        }
        self.at += 1;
        Some((key, value))
    }
}

fn flush(mut parts: Vec<Content>, text: String) -> Vec<Content> {
    parts.push(Content::Text(text));
    parts.retain(|part| !matches!(part, Content::Text(text) if text.is_empty()));
    parts
}

fn numeric(body: &str) -> Option<char> {
    let digits = body.strip_prefix('#')?;
    let code = match digits.strip_prefix(['x', 'X']) {
        Some(hex) => u32::from_str_radix(hex, HEX_RADIX).ok()?,
        None => digits.parse().ok()?,
    };
    char::from_u32(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn elements(content: &[Content]) -> Vec<&Element> {
        content.iter().filter_map(|c| if let Content::Element(e) = c { Some(e) } else { None }).collect()
    }

    #[test]
    fn nested_elements_and_attributes_are_read() {
        let content = parse("<summary>A <see cref=\"B\"/> c.</summary>\n<param name='x'>d</param>").unwrap_or_default();
        let found = elements(&content);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].text(), "A  c.");
        assert_eq!(found[1].attribute("name"), Some("x"));
    }

    #[test]
    fn malformed_blocks_are_rejected() {
        for bad in ["<a>", "<a></b>", "</a>", "<a b=c/>", "x < y", "a & b", "<a b=\"1/>"] {
            assert!(parse(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn the_first_character_skips_leading_blanks_and_stops_at_an_element() {
        let content = parse("<a>  Text</a><b> <c/>x</b><d>  </d>").unwrap_or_default();
        let found: Vec<Option<char>> = elements(&content).iter().map(|e| e.first_character()).collect();
        assert_eq!(found, [Some('T'), None, None]);
    }

    #[test]
    fn entities_comments_and_cdata_are_decoded() {
        let content = parse("<a>&lt;&#65;&#x42;<!-- c --><![CDATA[<z>]]></a>").unwrap_or_default();
        let found = elements(&content);
        assert_eq!(found.first().map(|e| e.text()), Some("<AB<z>".to_owned()));
    }
}
