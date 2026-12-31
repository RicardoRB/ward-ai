//! The names that the sources of the compiled dialect (`.pyx` and `.pxd`) use: the attributes they
//! read, the names they call or decorate with, and the names they import. The dialect is not
//! parsed: a lexical scan skips comments and string literals, but not the fields of an f-string,
//! which are code.
//!
//! shortcut: a name followed by `(` after another name is a C declaration, and a name that is only
//! passed around is seen where it is imported; a parser of the dialect would be the upgrade.

/// The files of the dialect.
pub(super) const PATTERNS: [&str; 2] = ["*.pyx", "*.pxd"];

/// The words that may stand before a call, unlike a type or `def` before a declared name.
const BEFORE_CALL: [&str; 16] = ["and", "assert", "await", "elif", "else", "from", "if", "in", "is", "not", "or", "raise", "return", "while", "with", "yield"];
/// The words that are never a use of a name of the project.
const KEYWORDS: [&str; 25] = [
    "and", "as", "assert", "await", "cdef", "cimport", "class", "cpdef", "def", "elif", "else", "except", "for", "from", "if", "import", "in", "is",
    "not", "or", "raise", "return", "while", "with", "yield",
];
const STORES: [&str; 14] = ["=", "+=", "-=", "*=", "/=", "//=", "%=", "**=", ">>=", "<<=", "&=", "^=", "|=", "@="];
/// The operators of more than one character, longest first.
const OPERATORS: [&str; 24] = [
    "**=", "//=", ">>=", "<<=", "...", "->", ":=", "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "&=", "^=", "|=", "@=", "**", "//", "<<", ">>",
];
const TRIPLE: usize = 3;

#[derive(Clone, Copy)]
enum Token<'t> {
    Word(&'t str),
    Operator(&'t str),
    /// The end of a logical line, or `;`.
    End,
}

/// The names that the file at `path` uses; none when it is not of the dialect.
pub(super) fn names_used<'t>(path: &str, text: &'t str) -> Vec<&'t str> {
    if !PATTERNS.iter().any(|pattern| path.ends_with(&pattern[1..])) {
        return Vec::new();
    }
    let mut tokens = Vec::new();
    lex(text, &mut tokens);
    uses(&tokens)
}

fn uses<'t>(tokens: &[Token<'t>]) -> Vec<&'t str> {
    let mut found = Vec::new();
    for statement in tokens.split(|token| matches!(token, Token::End | Token::Operator(":"))) {
        if is_import(statement) {
            imported(statement, &mut found);
        } else {
            spelled(statement, &mut found);
        }
    }
    found
}

/// The words of `statement` that read an attribute, call or decorate.
fn spelled<'t>(statement: &[Token<'t>], found: &mut Vec<&'t str>) {
    for (at, token) in statement.iter().enumerate() {
        if let Token::Word(word) = token
            && !KEYWORDS.contains(word)
            && is_use(at.checked_sub(1).map(|before| statement[before]), statement.get(at + 1))
        {
            found.push(*word);
        }
    }
}

/// Whether the word between `before` and `after` reads an attribute, calls or decorates.
fn is_use(before: Option<Token>, after: Option<&Token>) -> bool {
    match (before, after) {
        (Some(Token::Operator(".")), Some(Token::Operator(next))) => !STORES.contains(next),
        (Some(Token::Operator(".") | Token::Operator("@")), _) => true,
        (before, Some(Token::Operator("("))) => match before {
            Some(Token::Word(word)) => BEFORE_CALL.contains(&word),
            // `double[:] name(` declares.
            Some(Token::Operator(operator)) => operator != "]",
            Some(Token::End) | None => true,
        },
        _ => false,
    }
}

/// `import …`, `cimport …`, `from … import …` and `from … cimport …`.
fn is_import(statement: &[Token]) -> bool {
    match statement.first() {
        Some(Token::Word("import" | "cimport")) => true,
        Some(Token::Word("from")) => statement.iter().any(|token| matches!(token, Token::Word("import" | "cimport"))),
        _ => false,
    }
}

/// The names that an import statement brings in; not their aliases, nor the module they come from.
fn imported<'t>(statement: &[Token<'t>], found: &mut Vec<&'t str>) {
    let mut alias = false;
    let names = statement.iter().skip_while(|token| !matches!(token, Token::Word("import" | "cimport")));
    for token in names {
        if let Token::Word(word) = token {
            if !alias && !KEYWORDS.contains(word) {
                found.push(word);
            }
            alias = *word == "as";
        }
    }
}

/// Appends the tokens of `text`; a line inside brackets or after `\` goes on.
fn lex<'t>(text: &'t str, tokens: &mut Vec<Token<'t>>) {
    let mut depth = 0_usize;
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let length = match first {
            '#' => rest.find('\n').unwrap_or(rest.len()),
            '"' | '\'' => string(rest, "", tokens),
            '\\' => rest.len() - rest[1..].trim_start_matches(['\r', '\n']).len(),
            '\n' => {
                if depth == 0 {
                    tokens.push(Token::End);
                }
                1
            }
            ';' => {
                tokens.push(Token::End);
                1
            }
            _ if first.is_alphanumeric() || first == '_' => word(rest, tokens),
            _ if first.is_whitespace() => first.len_utf8(),
            _ => {
                match first {
                    '(' | '[' | '{' => depth += 1,
                    ')' | ']' | '}' => depth = depth.saturating_sub(1),
                    _ => {}
                }
                let length = OPERATORS.iter().find(|operator| rest.starts_with(**operator)).map_or(first.len_utf8(), |operator| operator.len());
                tokens.push(Token::Operator(&rest[..length]));
                length
            }
        };
        rest = &rest[length..];
    }
}

/// Reads a name, a number or a string with its prefix, and gives its length.
fn word<'t>(rest: &'t str, tokens: &mut Vec<Token<'t>>) -> usize {
    let length = rest.find(|c: char| !c.is_alphanumeric() && c != '_').unwrap_or(rest.len());
    let (found, after) = rest.split_at(length);
    if after.starts_with(['"', '\'']) && found.len() <= 2 && found.chars().all(|c| "rRbBuUfF".contains(c)) {
        return length + string(after, found, tokens);
    }
    if !found.starts_with(|c: char| c.is_ascii_digit()) {
        tokens.push(Token::Word(found));
    }
    length
}

/// Skips the string literal that `rest` opens, keeping the fields of an f-string, and gives its
/// length.
fn string<'t>(rest: &'t str, prefix: &str, tokens: &mut Vec<Token<'t>>) -> usize {
    let quote = &rest[..1];
    let triple = rest.as_bytes().get(..TRIPLE).is_some_and(|start| start.iter().all(|byte| *byte == start[0]));
    let width = if triple { TRIPLE } else { 1 };
    let mut at = width;
    while at < rest.len() {
        let tail = &rest[at..];
        if tail.as_bytes().get(..width).is_some_and(|end| end.iter().all(|byte| *byte == quote.as_bytes()[0])) {
            return at + width;
        }
        let Some(next) = tail.chars().next() else { break };
        at += match next {
            '\\' => 1 + tail[1..].chars().next().map_or(0, char::len_utf8),
            '\n' if !triple => return at,
            '{' if prefix.contains(['f', 'F']) => field(tail, tokens),
            _ => next.len_utf8(),
        };
    }
    rest.len()
}

/// Lexes the replacement field that `rest` opens and gives its length; `{{` is a brace of the text.
fn field<'t>(rest: &'t str, tokens: &mut Vec<Token<'t>>) -> usize {
    if rest[1..].starts_with('{') {
        return 2;
    }
    let mut depth = 0_usize;
    let end = rest.char_indices().find_map(|(at, next)| {
        match next {
            '{' => depth += 1,
            '}' => depth -= 1,
            _ => {}
        }
        (depth == 0).then_some(at)
    });
    let Some(end) = end else { return 1 };
    tokens.push(Token::End);
    lex(&rest[1..end], tokens);
    tokens.push(Token::End);
    end + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn used(text: &str) -> Vec<&str> {
        names_used("m.pyx", text)
    }

    #[test]
    fn attributes_read_after_a_dot_are_used_but_stored_ones_are_not() {
        let text = "a = parser._offsets\nself.stored = 1\nself.added += 1\nif self.flag == 1:\n    del self.gone\nx = obj.first.second\n";
        assert_eq!(used(text), ["_offsets", "flag", "gone", "first", "second"]);
    }

    #[test]
    fn called_and_decorating_names_are_used_but_declared_ones_are_not() {
        let text = "@traced\ndef plain(a=make()):\n    return helper(a)\ncdef int typed(int x):\n    cdef int y = compute(x)\ncpdef object *pointed(x)\ncdef double[:] viewed(x)\ncdef class Child(Base):\n    pass\nx = 1; run()\nraise Problem() from cause()\n";
        assert_eq!(used(text), ["traced", "make", "helper", "compute", "pointed", "run", "Problem", "cause"]);
    }

    #[test]
    fn imported_names_are_used_without_their_aliases_and_modules() {
        let text = "from pkg.mod cimport (one,\n    two as other)\nfrom . import three\ntry: import four.five\nexcept: pass\nraise error from cause\n";
        assert_eq!(used(text), ["one", "two", "three", "four", "five"]);
    }

    #[test]
    fn comments_and_strings_use_nothing_but_the_fields_of_an_f_string_do() {
        let text = "# a.comment()\nx = 'a.single' \"b.double\" r'c.raw\\' d.still'\n\"\"\"\ne.doc()\n\"\"\"\ny = f'{self.port}:{{f.literal}} {get()!r}'\nz = 1.5\n";
        assert_eq!(used(text), ["port", "get"]);
    }

    #[test]
    fn other_files_use_nothing_here() {
        assert!(names_used("page.html", "a.b()").is_empty());
    }

    #[test]
    fn text_that_ends_inside_a_string_or_a_field_is_read_to_its_end() {
        assert_eq!(used("a.b\nx = 'é"), ["b"]);
        assert_eq!(used("x = f'{a.c"), Vec::<&str>::new());
        assert_eq!(used("x = '''\\"), Vec::<&str>::new());
    }
}
