//! The functions around a token, which tell whether `yield` and `await` are operators there.

use super::code::Code;

/// Whether a function lets `yield` and `await` be operators.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Body {
    pub(super) generator: bool,
    pub(super) asynchronous: bool,
}

/// How far back the `=>` of an expression body is looked for.
/// shortcut: a `yield` or `await` further from its arrow counts as outside of it; raise it when a
/// real file needs more.
const ARROW_REACH: usize = 1000;

/// The functions of a file.
pub(super) struct Functions<'a>(pub(super) & 'a Code);

impl Functions<'_> {
    /// The kind of the function whose parameters or body hold the token at `at`; none outside of
    /// every function.
    pub(super) fn body_around(&self, at: usize) -> Option<Body> {
        let mut inner = at;
        loop {
            if let Some(arrow) = self.arrow_before(inner) {
                return Some(self.arrow_body(arrow));
            }
            let open = self.0.tokens[inner].around?;
            let body = match self.0.text(open) {
                "{" => self.block_body(open),
                "(" => self.function_parameters(open),
                _ => None,
            };
            if body.is_some() {
                return body;
            }
            inner = open;
        }
    }

    /// The `=>` whose expression body holds the token at `at`.
    fn arrow_before(&self, at: usize) -> Option<usize> {
        let step = |from: usize| self.0.sibling_before(from).filter(|_| !self.0.starts_after_line_break(from));
        std::iter::successors(step(at), |before| step(*before))
            .take(ARROW_REACH)
            .take_while(|before| !matches!(self.0.text(*before), "," | ";")).find(|before| self.0.text(*before) == "=>")
    }

    fn arrow_body(&self, arrow: usize) -> Body {
        let asynchronous = self.0.sibling_before(arrow).is_some_and(|parameters| self.0.before(parameters, 1) == "async");
        Body { generator: false, asynchronous }
    }

    /// The function or method whose body opens at `open`.
    fn block_body(&self, open: usize) -> Option<Body> {
        if self.0.before(open, 1) == "=>" {
            return Some(self.arrow_body(open - 1));
        }
        let parameters = self.0.sibling_before(open).filter(|at| self.0.text(*at) == "(")?;
        let control = ["if", "for", "while", "switch", "catch", "with", "await"].contains(&self.0.before(parameters, 1));
        (!control).then(|| self.header(parameters).1)
    }

    /// The `function` whose parameters open at `open`.
    fn function_parameters(&self, open: usize) -> Option<Body> {
        let (function, body) = self.header(open);
        function.then_some(body)
    }

    /// What stands before the parameters that open at `open`: whether it is a `function`, and the
    /// kind of its body.
    fn header(&self, open: usize) -> (bool, Body) {
        let unnamed = matches!(self.0.before(open, 1), "function" | "*");
        let mut head = if unnamed { Some(open) } else { self.0.sibling_before(open) };
        let mut step = |word: &str| {
            let found = head.is_some_and(|at| self.0.before(at, 1) == word);
            if found {
                head = head.and_then(|at| at.checked_sub(1));
            }
            found
        };
        let generator = step("*");
        let function = step("function");
        (function, Body { generator, asynchronous: step("async") })
    }
}
