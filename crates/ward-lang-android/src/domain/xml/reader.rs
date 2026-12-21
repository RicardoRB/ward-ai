//! The recursive reader behind [`super::parse`].
use super::entities::decode;
use super::positions::Positions;
use super::XmlError;
use crate::domain::syntax;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;

type Parsed<T> = Result<T, XmlError>;

const MAX_DEPTH: usize = 200;
const COMMENT_START: &str = "<!--";
const COMMENT_END: &str = "-->";
const PI_START: &str = "<?";
const PI_END: &str = "?>";
const CDATA_START: &str = "<![CDATA[";
const CDATA_END: &str = "]]>";
const SELF_CLOSE: &str = "/>";

pub struct Reader<'a> {
    text: &'a [char],
    positions: &'a Positions,
    position: usize,
    depth: usize,
}

/// Entry points: building a reader and parsing a whole document.
impl<'a> Reader<'a> {
    pub fn new(text: &'a [char], positions: &'a Positions) -> Self {
        Self {
            text,
            positions,
            position: 0,
            depth: 0,
        }
    }

    pub fn document(&mut self) -> Parsed<SyntaxNode> {
        if self.at('\u{feff}') {
            self.position += 1;
        }
        self.skip_misc()?;
        if !self.at('<') {
            return Err(self.problem("expected the root element"));
        }
        let root = self.element()?;
        self.skip_misc()?;
        if self.position < self.text.len() {
            return Err(self.problem("unexpected content after the root element"));
        }
        Ok(root)
    }
}

/// Cursor primitives: looking at, skipping and expecting characters.
impl<'a> Reader<'a> {
    fn problem(&self, message: &str) -> XmlError {
        XmlError::new(message, self.position)
    }

    fn at(&self, expected: char) -> bool {
        self.text.get(self.position) == Some(&expected)
    }

    fn starts_with(&self, prefix: &str) -> bool {
        prefix
            .chars()
            .enumerate()
            .all(|(index, c)| self.text.get(self.position + index) == Some(&c))
    }

    fn index_of(&self, terminator: &str, from: usize) -> Option<usize> {
        let needle: Vec<char> = terminator.chars().collect();
        self.text
            .get(from..)?
            .windows(needle.len())
            .position(|window| window == needle.as_slice())
            .map(|found| found + from)
    }

    fn skip_space(&mut self) {
        while self.text.get(self.position).is_some_and(|c| c.is_whitespace()) {
            self.position += 1;
        }
    }

    fn skip_past(&mut self, terminator: &str, message: &str) -> Parsed<()> {
        let end = self.index_of(terminator, self.position).ok_or_else(|| self.problem(message))?;
        self.position = end + terminator.chars().count();
        Ok(())
    }

    fn expect(&mut self, expected: char) -> Parsed<()> {
        if !self.at(expected) {
            return Err(self.problem(&format!("expected '{expected}'")));
        }
        self.position += 1;
        Ok(())
    }
}

/// Grammar of the prolog, elements and attributes.
impl<'a> Reader<'a> {
    fn name(&mut self) -> Parsed<String> {
        let start = self.position;
        while self.text.get(self.position).is_some_and(|c| is_name_char(*c)) {
            self.position += 1;
        }
        if self.position == start {
            return Err(self.problem("expected a name"));
        }
        Ok(self.text[start..self.position].iter().collect())
    }

    /// Skips white space, comments, processing instructions and the XML declaration.
    fn skip_misc(&mut self) -> Parsed<()> {
        loop {
            self.skip_space();
            if self.starts_with(PI_START) {
                self.skip_past(PI_END, "unterminated processing instruction")?;
            } else if self.starts_with(COMMENT_START) {
                self.skip_past(COMMENT_END, "unterminated comment")?;
            } else if self.starts_with("<!DOCTYPE") {
                return Err(self.problem("a DOCTYPE is not supported"));
            } else {
                return Ok(());
            }
        }
    }

    fn element(&mut self) -> Parsed<SyntaxNode> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(self.problem("elements are nested too deeply"));
        }
        let start = self.position;
        self.position += 1;
        let name = self.name()?;
        let mut children = self.attributes()?;
        if self.starts_with(SELF_CLOSE) {
            self.position += SELF_CLOSE.len();
        } else {
            self.position += 1;
            self.content(&name, &mut children)?;
        }
        self.depth -= 1;
        Ok(SyntaxNode {
            kind: syntax::ELEMENT.into(),
            span: self.positions.span(start, self.position),
            fields: BTreeMap::from([(syntax::NAME.to_owned(), name)]).into(),
            children: children.into(),
        })
    }

    /// Reads the attributes up to the `>` or `/>` that ends the start tag.
    fn attributes(&mut self) -> Parsed<Vec<SyntaxNode>> {
        let mut attributes = Vec::new();
        let mut seen = BTreeSet::new();
        self.skip_space();
        while !self.at('>') && !self.starts_with(SELF_CLOSE) {
            if self.position >= self.text.len() {
                return Err(self.problem("unterminated start tag"));
            }
            let start = self.position;
            let attribute = self.attribute()?;
            if !seen.insert(attribute.fields[syntax::NAME].clone()) {
                return Err(XmlError::new("duplicate attribute", start));
            }
            attributes.push(attribute);
            self.skip_space();
        }
        Ok(attributes)
    }

    fn attribute(&mut self) -> Parsed<SyntaxNode> {
        let start = self.position;
        let name = self.name()?;
        self.skip_space();
        self.expect('=')?;
        self.skip_space();
        let quote = if self.at('"') {
            '"'
        } else if self.at('\'') {
            '\''
        } else {
            return Err(self.problem("expected a quoted attribute value"));
        };
        self.position += 1;
        let value_start = self.position;
        let value_end = self.text[value_start..]
            .iter()
            .position(|c| *c == quote)
            .map(|found| found + value_start)
            .ok_or_else(|| XmlError::new("unterminated attribute value", value_start))?;
        let value = decode(&self.text[value_start..value_end], value_start)?;
        self.position = value_end + 1;
        let (prefix, local) = name.split_once(':').unwrap_or(("", name.as_str()));
        let fields = [
            (syntax::NAME, name.as_str()),
            (syntax::PREFIX, prefix),
            (syntax::LOCAL, local),
            (syntax::VALUE, value.as_str()),
        ]
        .map(|(key, text)| (key.to_owned(), text.to_owned()));
        Ok(SyntaxNode {
            kind: syntax::ATTRIBUTE.into(),
            span: self.positions.span(start, self.position),
            fields: BTreeMap::from(fields).into(),
            children: Vec::new().into(),
        })
    }
}

/// Grammar of element content: nested elements, CDATA sections and character data.
impl<'a> Reader<'a> {
    /// Reads the content of an element up to and including its end tag.
    fn content(&mut self, name: &str, children: &mut Vec<SyntaxNode>) -> Parsed<()> {
        while !self.starts_with("</") {
            if self.position >= self.text.len() {
                return Err(self.problem(&format!("unterminated element {name}")));
            }
            self.content_item(children)?;
        }
        let start = self.position;
        self.position += 2;
        if self.name()? != name {
            return Err(XmlError::new(format!("end tag does not match {name}"), start));
        }
        self.skip_space();
        self.expect('>')
    }

    fn content_item(&mut self, children: &mut Vec<SyntaxNode>) -> Parsed<()> {
        if self.starts_with(COMMENT_START) {
            self.skip_past(COMMENT_END, "unterminated comment")
        } else if self.starts_with(PI_START) {
            self.skip_past(PI_END, "unterminated processing instruction")
        } else if self.starts_with(CDATA_START) {
            self.cdata(children)
        } else if self.at('<') {
            children.push(self.element()?);
            Ok(())
        } else {
            self.characters(children)
        }
    }

    fn cdata(&mut self, children: &mut Vec<SyntaxNode>) -> Parsed<()> {
        let start = self.position;
        let from = start + CDATA_START.len();
        let end = self
            .index_of(CDATA_END, from)
            .ok_or_else(|| XmlError::new("unterminated CDATA section", start))?;
        self.position = end + CDATA_END.len();
        let value: String = self.text[from..end].iter().collect();
        children.push(self.text_node(start, self.position, value));
        Ok(())
    }

    /// Reads text up to the next tag; text that is only white space is not kept.
    fn characters(&mut self, children: &mut Vec<SyntaxNode>) -> Parsed<()> {
        let start = self.position;
        let end = self.index_of("<", start).unwrap_or(self.text.len());
        self.position = end;
        let value = decode(&self.text[start..end], start)?;
        if !value.trim().is_empty() {
            children.push(self.text_node(start, end, value));
        }
        Ok(())
    }

    fn text_node(&self, start: usize, end: usize, value: String) -> SyntaxNode {
        SyntaxNode {
            kind: syntax::TEXT.into(),
            span: self.positions.span(start, end),
            fields: BTreeMap::from([(syntax::VALUE.to_owned(), value)]).into(),
            children: Vec::new().into(),
        }
    }
}

fn is_name_char(value: char) -> bool {
    value.is_alphanumeric() || matches!(value, '_' | ':' | '.' | '-')
}
