//! Skips comments and literals, so that no bracket or separator inside them is read as code. It
//! may be wrong on rare forms: the parser checks every piece that is cut from the text.

use super::syntax::Literals;

/// The most literals nested through interpolation that are followed.
const MAX_HOLES: usize = 16;

/// The quotes that open a multi-line string.
const TRIPLE: usize = 3;

/// The end of the comment that starts at `at`, when one does.
pub(super) fn comment_end(text: &[u8], at: usize, literals: Literals) -> Option<usize> {
    let rest = &text[at..];
    let line = if literals == Literals::Python { rest.starts_with(b"#") } else { rest.starts_with(b"//") };
    if line {
        return Some(find(text, at, b"\n").unwrap_or(text.len()));
    }
    if literals == Literals::Python || !rest.starts_with(b"/*") {
        return None;
    }
    let nested = matches!(literals, Literals::Rust | Literals::Kotlin | Literals::Swift);
    Some(block_end(text, at, nested))
}

fn block_end(text: &[u8], at: usize, nested: bool) -> usize {
    let mut depth = 1_usize;
    let mut next = at + 2;
    while next < text.len() && depth > 0 {
        if text[next..].starts_with(b"*/") {
            depth -= 1;
            next += 2;
        } else if nested && text[next..].starts_with(b"/*") {
            depth += 1;
            next += 2;
        } else {
            next += 1;
        }
    }
    next.min(text.len())
}

/// The first place at or after `from` where `what` stands.
pub(super) fn find(text: &[u8], from: usize, what: &[u8]) -> Option<usize> {
    let rest = text.get(from..)?;
    rest.windows(what.len()).position(|part| part == what).map(|place| from + place)
}

/// The end of the string or character literal that starts at `at`, when one does. A quote that is
/// not closed where its literal must end is an ordinary character.
pub(super) fn literal_end(text: &[u8], at: usize, literals: Literals) -> Option<usize> {
    Reader { text, literals }.literal(at, 0)
}

/// The end of the regular expression literal of JavaScript whose `/` is at `at`.
pub(super) fn regex_end(text: &[u8], at: usize) -> Option<usize> {
    let mut class = false;
    let mut next = at + 1;
    while next < text.len() {
        match text[next] {
            b'\n' => return None,
            b'\\' => next += 1,
            b'[' => class = true,
            b']' => class = false,
            b'/' if !class => return Some(next + 1),
            _ => {}
        }
        next += 1;
    }
    None
}

/// How the content of a quoted literal is read.
#[derive(Clone, Copy)]
struct Body {
    quote: u8,
    /// Whether `\` escapes the next character.
    escapes: bool,
    /// Whether the literal may hold line breaks.
    lines: bool,
    /// What opens an interpolation, and the bracket that closes it.
    hole: Option<(&'static [u8], u8)>,
}

impl Body {
    const fn line(quote: u8) -> Self {
        Self { quote, escapes: true, lines: false, hole: None }
    }
}

struct Reader<'a> {
    text: &'a [u8],
    literals: Literals,
}

// Where a literal starts and which form it has.
impl Reader<'_> {
    fn literal(&self, at: usize, holes: usize) -> Option<usize> {
        match *self.text.get(at)? {
            b'"' => self.double(at, holes),
            b'\'' => self.single(at, holes),
            b'`' => self.backtick(at, holes),
            b'r' | b'b' | b'c' if self.literals == Literals::Rust => self.raw_rust(at),
            b'#' if self.literals == Literals::Swift => self.hashed(at),
            b'@' | b'$' if self.literals == Literals::CSharp => self.prefixed(at, holes),
            _ => None,
        }
    }

    fn double(&self, at: usize, holes: usize) -> Option<usize> {
        if self.literals != Literals::Rust && self.text[at..].starts_with(b"\"\"\"") {
            return Some(self.triple(at, b'"'));
        }
        let hole: Option<(&'static [u8], u8)> = match self.literals {
            Literals::Kotlin => Some((b"${", b'}')),
            Literals::Swift => Some((b"\\(", b')')),
            _ => None,
        };
        let lines = self.literals == Literals::Rust;
        self.quoted(at + 1, Body { lines, hole, ..Body::line(b'"') }, holes)
    }

    fn single(&self, at: usize, holes: usize) -> Option<usize> {
        match self.literals {
            Literals::Swift => None,
            Literals::Rust => self.character(at),
            Literals::Python if self.text[at..].starts_with(b"'''") => Some(self.triple(at, b'\'')),
            _ => self.quoted(at + 1, Body::line(b'\''), holes),
        }
    }

    /// A Rust character literal; a `'` before a name with no closing quote is a lifetime.
    fn character(&self, at: usize) -> Option<usize> {
        let first = *self.text.get(at + 1)?;
        if first == b'\\' {
            return self.quoted(at + 1, Body::line(b'\''), 0);
        }
        // The leading one bits of a UTF-8 lead byte count its bytes; an ASCII byte has none.
        let width = first.leading_ones().max(1) as usize;
        (self.text.get(at + 1 + width) == Some(&b'\'')).then_some(at + width + 2)
    }

    fn backtick(&self, at: usize, holes: usize) -> Option<usize> {
        let body = match self.literals {
            Literals::Ecma => Body { lines: true, hole: Some((b"${", b'}')), ..Body::line(b'`') },
            _ => Body { escapes: false, ..Body::line(b'`') },
        };
        self.quoted(at + 1, body, holes)
    }

    /// The end of a string that opens with `quote` three times or more, closed by as many.
    fn triple(&self, at: usize, quote: u8) -> usize {
        let count = if self.literals == Literals::CSharp {
            self.text[at..].iter().take_while(|&&byte| byte == quote).count()
        } else {
            TRIPLE
        };
        let closing = vec![quote; count];
        find(self.text, at + count, &closing).map_or(self.text.len(), |end| end + count)
    }
}

// The content of a literal.
impl Reader<'_> {
    fn quoted(&self, from: usize, body: Body, holes: usize) -> Option<usize> {
        let mut next = from;
        while next < self.text.len() {
            if let Some((open, close)) = body.hole
                && self.text[next..].starts_with(open)
            {
                next = self.hole(next + open.len(), close, holes + 1)?;
                continue;
            }
            match self.text[next] {
                byte if byte == body.quote => return Some(next + 1),
                b'\n' if !body.lines => return None,
                b'\\' if body.escapes => next += 2,
                _ => next += 1,
            }
        }
        None
    }

    /// The end of the interpolation whose code starts at `from`: after its closing bracket.
    fn hole(&self, from: usize, close: u8, holes: usize) -> Option<usize> {
        if holes > MAX_HOLES {
            return None;
        }
        let open = if close == b'}' { b'{' } else { b'(' };
        let mut depth = 0_usize;
        let mut next = from;
        while next < self.text.len() {
            if let Some(end) = comment_end(self.text, next, self.literals) {
                next = end;
            } else if let Some(end) = self.literal(next, holes) {
                next = end;
            } else if self.text[next] == close && depth == 0 {
                return Some(next + 1);
            } else {
                depth = depth.saturating_add(usize::from(self.text[next] == open));
                depth = depth.saturating_sub(usize::from(self.text[next] == close));
                next += 1;
            }
        }
        None
    }

    /// `r"..."`, `r#"..."#` and their byte and C forms; anything else that starts so is a name.
    fn raw_rust(&self, at: usize) -> Option<usize> {
        let after_kind = at + usize::from(self.text[at] != b'r');
        if self.text.get(after_kind) != Some(&b'r') {
            return None;
        }
        self.hashed(after_kind + 1)
    }

    /// The end of a string between `#*"` at `from` and `"` with as many `#`.
    fn hashed(&self, from: usize) -> Option<usize> {
        let hashes = self.text.get(from..)?.iter().take_while(|&&byte| byte == b'#').count();
        let quote = from + hashes;
        if self.text.get(quote) != Some(&b'"') {
            return None;
        }
        let mut closing = vec![b'"'];
        closing.resize(hashes + 1, b'#');
        Some(find(self.text, quote + 1, &closing).map_or(self.text.len(), |end| end + closing.len()))
    }

    /// C#'s verbatim, interpolated and raw interpolated strings.
    fn prefixed(&self, at: usize, holes: usize) -> Option<usize> {
        let prefix = self.text[at..].iter().take_while(|&&byte| byte == b'@' || byte == b'$').count();
        let quote = at + prefix;
        if self.text.get(quote) != Some(&b'"') {
            return None;
        }
        let verbatim = self.text[at..quote].contains(&b'@');
        if !verbatim && self.text[quote..].starts_with(b"\"\"\"") {
            return Some(self.triple(quote, b'"'));
        }
        let interpolated = self.text[at..quote].contains(&b'$');
        self.sharp_string(quote + 1, verbatim, interpolated, holes)
    }

    fn sharp_string(&self, from: usize, verbatim: bool, interpolated: bool, holes: usize) -> Option<usize> {
        let mut next = from;
        while next < self.text.len() {
            let rest = &self.text[next..];
            if (verbatim && rest.starts_with(b"\"\"")) || (interpolated && rest.starts_with(b"{{")) {
                next += 2;
                continue;
            }
            match rest[0] {
                b'"' => return Some(next + 1),
                b'{' if interpolated => next = self.hole(next + 1, b'}', holes + 1)?,
                b'\\' if !verbatim => next += 2,
                b'\n' if !verbatim => return None,
                _ => next += 1,
            }
        }
        None
    }
}

#[cfg(test)]
mod tests;
