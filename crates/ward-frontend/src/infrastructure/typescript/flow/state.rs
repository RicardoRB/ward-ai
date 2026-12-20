//! What the token scan of the stripper remembers between tokens: the stack of open brackets
//! (`FlowFrame`, `FlowFrames`), the pending function and class headers (`FlowHeaders`) and the
//! open declaration lists (`FlowDeclarations`).

/// What a bracket opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FrameKind {
    Brace,
    Class,
    Params,
    Specifiers,
    Paren,
    Call,
    Other,
}

/// One open bracket: what it opens, and how many `?` wait for a colon.
#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
    pub(super) kind: FrameKind,
    pub(super) arrow: bool,
    pub(super) component: bool,
    pub(super) ternaries: usize,
}

impl Frame {
    pub(super) fn new(kind: FrameKind, arrow: bool, component: bool) -> Self {
        Self {
            kind,
            arrow,
            component,
            ternaries: 0,
        }
    }

    /// A frame that is neither arrow parameters nor a component header.
    pub(super) fn of(kind: FrameKind) -> Self {
        Self::new(kind, false, false)
    }
}

/// The function or component header being read.
#[derive(Clone, Copy, Default)]
pub(super) struct Header {
    /// Its parameters are still to come.
    pub(super) pending: bool,
    /// It is a component header, not a function's.
    pub(super) component: bool,
}

/// The scan state.
pub(super) struct State {
    frames: Vec<Frame>,
    pub(super) header: Header,
    pub(super) class_pending: bool,
    class_depth: usize,
    pub(super) declaring: bool,
    pub(super) decl_depth: usize,
    pub(super) expect_binding: bool,
    pub(super) annotation_at: isize,
}

// The stack of states.
impl State {
    pub(super) fn new() -> Self {
        Self {
            frames: vec![Frame::of(FrameKind::Brace)],
            header: Header::default(),
            class_pending: false,
            class_depth: 0,
            declaring: false,
            decl_depth: 0,
            expect_binding: false,
            annotation_at: -1,
        }
    }

    pub(super) fn depth(&self) -> usize {
        self.frames.len()
    }

    pub(super) fn top(&mut self) -> &mut Frame {
        let last = self.frames.len() - 1;
        &mut self.frames[last]
    }

    pub(super) fn top_kind(&self) -> FrameKind {
        self.frames.last().map_or(FrameKind::Brace, |f| f.kind)
    }

    pub(super) fn push(&mut self, frame: Frame) {
        self.frames.push(frame);
    }

    pub(super) fn pop(&mut self) -> Option<Frame> {
        self.frames.pop()
    }
}

// Declarations and bindings.
impl State {
    /// Tells whether a class header was seen and its body has not opened yet at this depth.
    pub(super) fn at_class_header(&self) -> bool {
        self.class_pending && self.depth() == self.class_depth
    }

    /// Remembers that a class header starts at the current depth.
    pub(super) fn start_class(&mut self) {
        self.class_pending = true;
        self.class_depth = self.depth();
    }

    /// Remembers that a `const`, `let` or `var` list starts at this depth.
    pub(super) fn start_declaration(&mut self) {
        self.declaring = true;
        self.decl_depth = self.depth();
        self.expect_binding = true;
    }

    /// Tells whether a declaration list is open at exactly this depth.
    pub(super) fn in_declaration_list(&self) -> bool {
        self.declaring && self.depth() == self.decl_depth
    }

    /// Tells whether the next name or pattern of an open declaration list is a binding.
    pub(super) fn at_binding(&self) -> bool {
        self.expect_binding && self.in_declaration_list()
    }

    /// Remembers the token index where the binding just read may carry a type annotation.
    pub(super) fn binding_read(&mut self, annotation: isize) {
        self.annotation_at = annotation;
        self.expect_binding = false;
    }
}
