//! The layout language of a formatter: text, breaks, indentation and groups.

/// A piece of layout. A formatter says where lines may break; the printer decides which do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Document {
    /// Text that may contain `\n`.
    Text(String),
    /// A break that prints `flat` when its group fits on the line.
    Line {
        /// What the break prints when it does not break.
        flat: String,
        /// Whether the break always breaks, and forces the groups around it to break.
        forced: bool,
    },
    /// Its body one level deeper.
    Indent(Box<Document>),
    /// Prints flat when it fits on the rest of the line, and breaks every line inside otherwise.
    Group(Box<Document>),
    /// The parts in order.
    Concat(Vec<Document>),
    /// One of two documents, by whether the enclosing group is broken.
    IfBreak {
        /// Printed when the group is broken.
        broken: Box<Document>,
        /// Printed when the group is flat.
        flat: Box<Document>,
    },
}

impl Document {
    /// Plain text.
    #[must_use]
    pub fn text(text: impl Into<String>) -> Self {
        Self::Text(text.into())
    }

    /// A break that prints a space when flat.
    #[must_use]
    pub fn line() -> Self {
        Self::Line {
            flat: " ".to_owned(),
            forced: false,
        }
    }

    /// A break that prints nothing when flat.
    #[must_use]
    pub const fn soft_line() -> Self {
        Self::Line {
            flat: String::new(),
            forced: false,
        }
    }

    /// A break that always breaks.
    #[must_use]
    pub const fn hard_line() -> Self {
        Self::Line {
            flat: String::new(),
            forced: true,
        }
    }

    /// `body` one level deeper.
    #[must_use]
    pub fn indent(body: Self) -> Self {
        Self::Indent(Box::new(body))
    }

    /// `body` as a group.
    #[must_use]
    pub fn group(body: Self) -> Self {
        Self::Group(Box::new(body))
    }

    /// `broken` in a broken group, `flat` in a flat one.
    #[must_use]
    pub fn if_break(broken: Self, flat: Self) -> Self {
        Self::IfBreak {
            broken: Box::new(broken),
            flat: Box::new(flat),
        }
    }

    /// The parts, one after the other.
    #[must_use]
    pub const fn concat(parts: Vec<Self>) -> Self {
        Self::Concat(parts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructors_build_the_matching_variant() {
        assert_eq!(Document::text("a"), Document::Text("a".into()));
        assert_eq!(
            Document::line(),
            Document::Line {
                flat: " ".into(),
                forced: false
            }
        );
        assert_eq!(
            Document::soft_line(),
            Document::Line {
                flat: String::new(),
                forced: false
            }
        );
        assert_eq!(
            Document::hard_line(),
            Document::Line {
                flat: String::new(),
                forced: true
            }
        );
        let inner = Document::text("b");
        assert_eq!(
            Document::indent(inner.clone()),
            Document::Indent(Box::new(inner.clone()))
        );
        assert_eq!(
            Document::group(inner.clone()),
            Document::Group(Box::new(inner.clone()))
        );
        assert_eq!(
            Document::if_break(inner.clone(), Document::text("c")),
            Document::IfBreak {
                broken: Box::new(inner.clone()),
                flat: Box::new(Document::text("c"))
            }
        );
        assert_eq!(
            Document::concat(vec![inner.clone()]),
            Document::Concat(vec![inner])
        );
    }
}
