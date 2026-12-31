//! The names that the sources of the compiled dialect (`.pyx`, `.pxd` and `.pxi`) use: the
//! attributes they read, the names they call or decorate with, the names they import, and the
//! attribute that `getattr` and its like name in a string, as in a `.py` file. A file with a star
//! import also uses every name it spells and does not declare. The dialect is not parsed: a lexical
//! scan skips comments and string literals, but not the fields of an f-string, which are code.
//!
//! shortcut: a name followed by `(` after another name is a C declaration, and a name that is only
//! passed around is seen where it is imported; a parser of the dialect would be the upgrade.

/// The files of the dialect.
pub(super) const PATTERNS: [&str; 3] = ["*.pyx", "*.pxd", "*.pxi"];

/// The words that may stand before a call, unlike a type or `def` before a declared name.
const BEFORE_CALL: [&str; 18] = ["and", "assert", "await", "del", "elif", "else", "except", "from", "if", "in", "is", "not", "or", "raise", "return", "while", "with", "yield"];
/// The words that are never a use of a name of the project.
const KEYWORDS: [&str; 26] = [
    "and", "as", "assert", "await", "cdef", "cimport", "class", "cpdef", "def", "del", "elif", "else", "except", "for", "from", "if", "import", "in", "is",
    "not", "or", "raise", "return", "while", "with", "yield",
];
const STORES: [&str; 14] = ["=", "+=", "-=", "*=", "/=", "//=", "%=", "**=", ">>=", "<<=", "&=", "^=", "|=", "@="];
/// The operators of more than one character, longest first.
const OPERATORS: [&str; 24] = [
    "**=", "//=", ">>=", "<<=", "...", "->", ":=", "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "&=", "^=", "|=", "@=", "**", "//", "<<", ">>",
];
/// The builtins that name an attribute by its string, with the arguments each takes.
const ATTRIBUTE_BUILTINS: [(&str, usize, usize); 4] = [("getattr", 2, 3), ("hasattr", 2, 2), ("setattr", 3, 3), ("delattr", 2, 2)];
/// The packages of C declarations that come with the compiler of the dialect.
const C_PACKAGES: [&str; 4] = ["cpython", "libc", "libcpp", "posix"];
const TRIPLE: usize = 3;

#[derive(Clone, Copy)]
enum Token<'t> {
    Word(&'t str),
    Operator(&'t str),
    /// The contents of a plain quoted string, with no prefix.
    Literal(&'t str),
    /// The end of a logical line, or `;`.
    End,
}

/// The names that the file at `path` uses; none when it is not of the dialect.
pub(super) fn names_used<'t>(path: &str, text: &'t str) -> Vec<&'t str> {
    if !PATTERNS.iter().any(|pattern| path.ends_with(&pattern[1..])) {
        return Vec::new();
    }
    let mut tokens = Vec::new();
    lex(text.strip_prefix('\u{feff}').unwrap_or(text), &mut tokens);
    uses(&tokens)
}

fn uses<'t>(tokens: &[Token<'t>]) -> Vec<&'t str> {
    let statements = || tokens.split(|token| matches!(token, Token::End | Token::Operator(":")));
    let starred = statements().any(is_star_import);
    let mut found = Vec::new();
    for statement in statements() {
        if is_import(statement) {
            imported(statement, &mut found);
        } else {
            spelled(statement, starred, &mut found);
        }
    }
    named_by_string(tokens, &mut found);
    found
}

/// The words of `statement` that read an attribute, call or decorate; in a file with a `starred`
/// import also those that stand for a name it does not declare.
fn spelled<'t>(statement: &[Token<'t>], starred: bool, found: &mut Vec<&'t str>) {
    for (at, token) in statement.iter().enumerate() {
        let before = at.checked_sub(1).map(|before| statement[before]);
        let after = statement.get(at + 1);
        if let Token::Word(word) = token
            && !KEYWORDS.contains(word)
            && (is_use(before, after) || starred && is_bare_use(before, after))
        {
            found.push(*word);
        }
    }
}

/// Whether the word between `before` and `after` is a name of its own that is not being declared:
/// not after a type, `def`, `class` or `as`, unless it is itself a type before another word.
fn is_bare_use(before: Option<Token>, after: Option<&Token>) -> bool {
    match before {
        Some(Token::Operator("." | "]")) => false,
        Some(Token::Word(word)) => BEFORE_CALL.contains(&word) || matches!(after, Some(Token::Word(_))),
        _ => true,
    }
}

/// Adds the attributes that `getattr(x, "name")` and its like name.
fn named_by_string<'t>(tokens: &[Token<'t>], found: &mut Vec<&'t str>) {
    for (at, pair) in tokens.windows(2).enumerate() {
        let [Token::Word(callee), Token::Operator("(")] = pair else { continue };
        let method = at > 0 && matches!(tokens[at - 1], Token::Operator("."));
        let Some((_, least, most)) = ATTRIBUTE_BUILTINS.iter().find(|(builtin, ..)| builtin == callee && !method) else { continue };
        let arguments = arguments(&tokens[at + pair.len()..]);
        if let [_, [Token::Literal(name)], ..] = arguments.as_slice()
            && (*least..=*most).contains(&arguments.len())
            && is_identifier(name)
        {
            found.push(name);
        }
    }
}

/// The arguments of the call whose `(` comes before `rest`.
fn arguments<'a, 't>(rest: &'a [Token<'t>]) -> Vec<&'a [Token<'t>]> {
    let (mut found, mut depth, mut start) = (Vec::new(), 0_usize, 0);
    for (at, token) in rest.iter().enumerate() {
        match token {
            Token::Operator("(" | "[" | "{") => depth += 1,
            Token::Operator(")" | "]" | "}") if depth > 0 => depth -= 1,
            Token::Operator(")") => {
                // A trailing comma ends no argument.
                if start < at {
                    found.push(&rest[start..at]);
                }
                return found;
            }
            Token::Operator(",") if depth == 0 => {
                found.push(&rest[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    Vec::new()
}

fn is_identifier(word: &str) -> bool {
    word.starts_with(|c: char| c.is_alphabetic() || c == '_') && word.chars().all(|c| c.is_alphanumeric() || c == '_')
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
            Some(Token::Literal(_) | Token::End) | None => true,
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

/// Whether the statement imports every name of a module that may be one of the project: the
/// packages of C declarations that the compiler brings are not.
fn is_star_import(statement: &[Token]) -> bool {
    is_import(statement)
        && statement.iter().any(|token| matches!(token, Token::Operator("*")))
        && !matches!(statement.get(1), Some(Token::Word(module)) if C_PACKAGES.contains(module))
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
            if !triple && prefix.is_empty() {
                tokens.push(Token::Literal(&rest[width..at]));
            }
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
    fn a_string_names_an_attribute_to_getattr_and_its_like_as_in_a_python_file() {
        let text = "getattr(obj, 'got', None)\nhasattr(obj[1:2], \"held\")\nsetattr(obj, 'put', (1, 2))\ndelattr(obj,\n    'gone')\n";
        assert_eq!(used(text), ["getattr", "hasattr", "setattr", "delattr", "got", "held", "put", "gone"]);
        let other = "getattr(obj, f'{x}')\ngetattr(obj, 'a.b')\ngetattr(obj, 'few' + x)\nsetattr(obj, 'short')\nobj.getattr(o, 'method')\nshow(obj, 'plain')\n";
        assert_eq!(used(other), ["getattr", "getattr", "getattr", "setattr", "getattr", "show"]);
    }

    #[test]
    fn a_byte_order_mark_does_not_hide_the_first_import() {
        assert_eq!(used("\u{feff}from pkg.m import helper\n"), ["helper"]);
    }

    #[test]
    fn a_star_import_makes_every_name_that_is_not_declared_a_use() {
        let text = "from m import *\ncb = helper\nmap(mapped, z)\nisinstance(x, Shape)\ncdef class Q(Base):\n    ...\nraise Problem\nMaker.create()\ncdef Typed item = other\ndef declared():\n    ...\ncdef int local = 0\n";
        assert_eq!(used(text), ["cb", "helper", "map", "mapped", "z", "isinstance", "x", "Shape", "Base", "Problem", "Maker", "create", "Typed", "other", "int"]);
        assert_eq!(used("cb = helper\nisinstance(x, Shape)\n"), ["isinstance"]);
        assert_eq!(used("from libc.stdint cimport *\ncb = helper\n"), Vec::<&str>::new());
        assert_eq!(used("from .libc cimport *\ncb = helper\n"), ["cb", "helper"]);
    }

    #[test]
    fn an_include_file_is_read_and_a_template_is_not() {
        assert_eq!(names_used("m.pxi", "a.b\n"), ["b"]);
        assert!(names_used("m.pyx.in", "a.b\n").is_empty());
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
