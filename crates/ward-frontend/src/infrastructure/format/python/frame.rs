//! The layout items of one bracket pair, or of the logical line itself (the root frame). A bracket
//! frame may break after its opening bracket and before its closing bracket.

use ward_analysis_engine::domain::format::Document;

const OPENING_PARENTHESIS: &str = "(";
const COLON: &str = ":";
const COMMA: &str = ",";

pub(super) struct Frame {
    opener: Option<String>,
    subscript: bool,
    pub(super) items: Vec<Document>,
    annotated: bool,
}

impl Frame {
    /// The frame of a logical line.
    pub(super) const fn root() -> Self {
        Self {
            opener: None,
            subscript: false,
            items: Vec::new(),
            annotated: false,
        }
    }

    /// The frame of a bracket; `subscript` tells that it starts a subscript.
    pub(super) fn bracket(opener: &str, subscript: bool) -> Self {
        Self {
            opener: Some(opener.to_owned()),
            subscript,
            items: Vec::new(),
            annotated: false,
        }
    }

    pub(super) const fn is_root(&self) -> bool {
        self.opener.is_none()
    }

    pub(super) fn is_parenthesis(&self) -> bool {
        self.opener.as_deref() == Some(OPENING_PARENTHESIS)
    }

    pub(super) fn opener(&self) -> &str {
        self.opener.as_deref().unwrap_or_default()
    }

    pub(super) const fn subscript(&self) -> bool {
        self.subscript
    }

    /// Whether the current argument of a parenthesis has an annotation, so that its default value
    /// takes spaces around the equals sign.
    pub(super) const fn annotated(&self) -> bool {
        self.annotated
    }

    /// Records a token for the annotation state of the current argument.
    pub(super) fn mark(&mut self, text: &str) {
        if text == COMMA {
            self.annotated = false;
        } else if text == COLON && self.is_parenthesis() {
            self.annotated = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_annotation_lasts_until_the_next_comma() {
        let mut frame = Frame::bracket("(", false);
        assert!(frame.is_parenthesis() && !frame.is_root() && !frame.annotated());
        frame.mark(":");
        assert!(frame.annotated());
        frame.mark(",");
        assert!(!frame.annotated());
    }

    #[test]
    fn a_colon_outside_a_parenthesis_annotates_nothing() {
        let mut frame = Frame::bracket("[", true);
        frame.mark(":");
        assert!(!frame.annotated() && frame.subscript() && frame.opener() == "[");
        assert!(Frame::root().is_root() && Frame::root().opener().is_empty());
    }
}
