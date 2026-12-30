//! Parses a type from its tokens, as 0.12.x `TyParser`, `SigParser`, `ObjectTypeParser` and
//! `TupleParser` do: what the parser does not read, such as a conditional or a mapped type, is an
//! unknown type.

use super::model::{Member, Param, Sig, TsType};
use super::tree::{TokenCursor, is_punctuation};

const MODIFIERS: [&str; 4] = ["readonly", "public", "private", "protected"];
const KEYWORDS: [&str; 6] = ["keyof", "typeof", "infer", "unique", "import", "extends"];

/// The type that `tokens` spell, or an unknown type when they spell something else.
pub fn parse(tokens: Vec<String>) -> TsType {
    let mut parser = TyParser { cursor: TokenCursor::new(tokens) };
    let ty = parser.ty();
    if parser.cursor.has_failed() || !parser.cursor.is_finished() { TsType::Unknown } else { ty }
}

struct TyParser {
    cursor: TokenCursor,
}

/// What the reader of types and the reader of their outlines share: how `|` and `&` join types.
pub(super) trait TypeReader {
    fn cursor(&mut self) -> &mut TokenCursor;

    /// One type that neither `|` nor `&` joins.
    fn postfix(&mut self) -> TsType;

    fn union(&mut self) -> TsType {
        self.cursor().accept("|");
        let mut parts = vec![self.intersection()];
        while !self.cursor().has_failed() && self.cursor().accept("|") {
            parts.push(self.intersection());
        }
        if parts.len() == 1 { parts.remove(0) } else { TsType::Union(parts) }
    }

    fn intersection(&mut self) -> TsType {
        self.cursor().accept("&");
        let mut parts = vec![self.postfix()];
        while !self.cursor().has_failed() && self.cursor().accept("&") {
            parts.push(self.postfix());
        }
        if parts.len() == 1 { parts.remove(0) } else { TsType::Inter(parts) }
    }
}

impl TypeReader for TyParser {
    fn cursor(&mut self) -> &mut TokenCursor {
        &mut self.cursor
    }

    fn postfix(&mut self) -> TsType {
        let mut current = self.primary();
        while !self.cursor.has_failed() && self.cursor.at("[") {
            if self.cursor.peek(1) != "]" {
                return self.cursor.fail();
            }
            self.cursor.skip(2);
            current = TsType::array_of(current);
        }
        current
    }
}

impl TyParser {
    fn ty(&mut self) -> TsType {
        if self.cursor.has_failed() {
            return TsType::Unknown;
        }
        let first = self.union();
        if self.cursor.at("extends") { self.cursor.fail() } else { first }
    }

    fn primary(&mut self) -> TsType {
        // `unique symbol` is a `symbol`
        if self.cursor.peek(1) == "symbol" {
            self.cursor.accept("unique");
        }
        let token = self.cursor.peek(0);
        if token.is_empty() || KEYWORDS.contains(&token) {
            return self.cursor.fail();
        }
        self.skip_modifiers();
        match self.cursor.peek(0) {
            "(" => self.parenthesized(),
            "<" => self.function(),
            "{" => self.object_type(),
            "[" => self.tuple(),
            _ => self.named(),
        }
    }

    fn parenthesized(&mut self) -> TsType {
        if self.cursor.is_function_ahead() {
            return self.function();
        }
        self.cursor.skip(1);
        let inner = self.ty();
        self.cursor.require(")");
        inner
    }

    fn named(&mut self) -> TsType {
        let first = self.cursor.peek(0).to_owned();
        if first == "new" || is_punctuation(&first) || first.starts_with('`') {
            return self.cursor.fail();
        }
        self.cursor.skip(1);
        // a string literal type is written with either quote and read with one
        let mut name = first.strip_prefix('\'').and_then(|rest| rest.strip_suffix('\'')).map_or_else(|| first.clone(), |inner| format!("\"{inner}\""));
        while self.cursor.at(".") && !self.cursor.peek(1).is_empty() {
            name.push('.');
            name.push_str(self.cursor.peek(1));
            self.cursor.skip(2);
        }
        let args = self.type_arguments();
        if self.cursor.has_failed() { TsType::Unknown } else { TsType::Named(name, args, None) }
    }

    // TupleParser
    fn tuple(&mut self) -> TsType {
        self.cursor.skip(1);
        let mut elements = Vec::new();
        while !self.cursor.has_failed() && !self.cursor.at("]") {
            self.cursor.accept("...");
            // `[a?: T]` and `[T?]` are elements that may be missing
            let labelled = self.cursor.peek(1) == "?" && self.cursor.peek(2) == ":";
            self.skip_label();
            let element = self.ty();
            let optional = self.cursor.accept("?") || labelled;
            elements.push(if optional { TsType::Union(vec![element, TsType::named("undefined")]) } else { element });
            if !self.cursor.at("]") {
                self.cursor.require(",");
            }
        }
        self.cursor.require("]");
        if self.cursor.has_failed() { TsType::Unknown } else { TsType::Tuple(elements) }
    }
}

/// Function types and signatures.
impl TyParser {
    fn skip_modifiers(&mut self) {
        while MODIFIERS.contains(&self.cursor.peek(0)) && !self.cursor.peek(1).is_empty() && !is_punctuation(self.cursor.peek(1)) {
            self.cursor.skip(1);
        }
    }

    fn function(&mut self) -> TsType {
        let sig = self.signature("=>");
        if self.cursor.has_failed() { TsType::Unknown } else { TsType::Fn(Box::new(sig)) }
    }

    // SigParser
    fn signature(&mut self, arrow: &str) -> Sig {
        let type_params = self.type_params();
        self.cursor.require("(");
        let mut params = Vec::new();
        while !self.cursor.has_failed() && !self.cursor.at(")") {
            if let Some(param) = self.param() {
                params.push(param);
            }
            if !self.cursor.at(")") {
                self.cursor.require(",");
            }
        }
        self.cursor.require(")");
        self.cursor.require(arrow);
        let returns = self.return_type();
        Sig { type_params, params, returns, guard: None }
    }

    fn return_type(&mut self) -> TsType {
        if self.cursor.peek(1) == "is" && !is_punctuation(self.cursor.peek(0)) {
            self.cursor.skip(2);
            self.ty();
            return TsType::named("boolean");
        }
        if self.cursor.at("asserts") && !is_punctuation(self.cursor.peek(1)) {
            self.cursor.skip(1);
            let narrows = self.cursor.peek(1) == "is";
            self.cursor.skip(if narrows { 2 } else { 1 });
            if narrows {
                self.ty();
            }
            return TsType::named("void");
        }
        self.ty()
    }

    fn type_params(&mut self) -> Vec<String> {
        let mut names = Vec::new();
        if !self.cursor.accept("<") {
            return names;
        }
        let mut depth: i64 = 1;
        let mut expect_name = true;
        while !self.cursor.has_failed() && depth > 0 && self.cursor.is_open() {
            let token = self.cursor.take();
            depth += match token.as_str() {
                "<" => 1,
                ">" => -1,
                _ => 0,
            };
            if depth == 1 {
                if token == "," {
                    expect_name = true;
                } else if expect_name && !is_punctuation(&token) && token != "const" {
                    names.push(token);
                    expect_name = false;
                }
            }
        }
        if depth > 0 {
            self.cursor.fail();
        }
        names
    }

    fn param(&mut self) -> Option<Param> {
        let rest = self.cursor.accept("...");
        let name = self.cursor.peek(0).to_owned();
        if is_punctuation(&name) || name.is_empty() {
            self.cursor.fail();
            return None;
        }
        self.cursor.skip(1);
        let optional = self.cursor.accept("?");
        let declared = if self.cursor.accept(":") { self.ty() } else { TsType::Unknown };
        (name != "this").then_some(Param { name, ty: declared, optional, rest })
    }

    fn callable(&mut self, name: String, flags: u32) -> Member {
        let sig = self.signature(":");
        Member::new(name, TsType::Fn(Box::new(sig.clone())), vec![sig], flags, Vec::new())
    }
}

/// Object types.
impl TyParser {
    // ObjectTypeParser
    fn object_type(&mut self) -> TsType {
        self.cursor.skip(1);
        let mut members = Vec::new();
        while !self.cursor.has_failed() && !self.cursor.at("}") {
            members.push(self.member());
            if !self.cursor.accept(";") {
                self.cursor.accept(",");
            }
        }
        self.cursor.require("}");
        if self.cursor.has_failed() { TsType::Unknown } else { TsType::Obj(members) }
    }

    fn member(&mut self) -> Member {
        let flags = self.readonly_flag();
        if self.cursor.at("(") || self.cursor.at("<") {
            return self.callable("()".to_owned(), flags);
        }
        if self.cursor.at("[") {
            return self.index_member(flags);
        }
        let name = unquote_member(self.cursor.peek(0));
        let construct = name == "new" && matches!(self.cursor.peek(1), "(" | "<");
        if name.is_empty() || construct {
            self.cursor.fail();
            return Member::new("?", TsType::Unknown, Vec::new(), 0, Vec::new());
        }
        self.cursor.skip(1);
        let all = flags | if self.cursor.accept("?") { Member::OPTIONAL } else { 0 };
        if self.cursor.at("(") || self.cursor.at("<") {
            return self.callable(name, all);
        }
        self.cursor.require(":");
        let ty = self.ty();
        Member::new(name, ty, Vec::new(), all, Vec::new())
    }

    fn readonly_flag(&mut self) -> u32 {
        if self.cursor.at("readonly") && !is_punctuation(self.cursor.peek(1)) && self.cursor.peek(1) != ":" {
            self.cursor.skip(1);
            return Member::READONLY;
        }
        0
    }

    fn index_member(&mut self, flags: u32) -> Member {
        self.cursor.skip(1);
        while !self.cursor.has_failed() && !self.cursor.at("]") {
            self.cursor.skip(1);
            if !self.cursor.is_open() {
                self.cursor.fail();
            }
        }
        self.cursor.require("]");
        self.cursor.require(":");
        let ty = self.ty();
        Member::new("[]", ty, Vec::new(), flags, Vec::new())
    }

    fn skip_label(&mut self) {
        let colon = if self.cursor.peek(1) == "?" { 2 } else { 1 };
        if !is_punctuation(self.cursor.peek(0)) && self.cursor.peek(colon) == ":" {
            self.cursor.skip(colon + 1);
        }
    }

    fn type_arguments(&mut self) -> Vec<TsType> {
        let mut args = Vec::new();
        if self.cursor.accept("<") {
            while !self.cursor.has_failed() && !self.cursor.at(">") {
                args.push(self.ty());
                if !self.cursor.at(">") {
                    self.cursor.require(",");
                }
            }
            self.cursor.require(">");
        }
        args
    }
}

fn unquote_member(token: &str) -> String {
    let mut chars = token.chars();
    let quoted = token.chars().count() >= 2 && matches!(chars.next(), Some('"' | '\''));
    if !quoted {
        return token.to_owned();
    }
    chars.next_back();
    chars.as_str().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn printed(text: &str) -> String {
        parse(text.split(' ').map(str::to_owned).collect()).print()
    }

    #[test]
    fn types_print_as_typescript_writes_them() {
        assert_eq!(printed("Map < string , number [ ] >"), "Map<string, number[]>");
        assert_eq!(printed("( a : string , b ? : number ) => void"), "(a: string, b?: number) => void");
        assert_eq!(printed("{ readonly a : string ; m ( ) : void }"), "{ readonly a: string; m(): void; }");
        assert_eq!(printed("[ a : string , number ]"), "[string, number]");
        assert_eq!(printed("( string | number ) [ ]"), "(string | number)[]");
        assert_eq!(printed("( x : unknown ) => x is string"), "(x: unknown) => boolean");
    }

    #[test]
    fn what_the_parser_does_not_read_is_unknown() {
        assert_eq!(printed("keyof T"), "unknown");
        assert_eq!(printed("T extends U ? X : Y"), "unknown");
        assert_eq!(printed("A B"), "unknown");
    }

    #[test]
    fn primitives_literals_generics_functions_and_objects_print_as_the_compiler_prints_them() {
        for (source, expected) in [
            ("string", "string"),
            ("\"a\" | 1 | true", "\"a\" | 1 | true"),
            ("string [ ]", "string[]"),
            ("A & B", "A & B"),
            ("Promise < Map < string , number [ ] > >", "Promise<Map<string, number[]>>"),
            ("NS . Inner < T >", "NS.Inner<T>"),
            ("< T > ( v : T ) => T", "<T>(v: T) => T"),
            ("{ a : number ; b ? : string }", "{ a: number; b?: string; }"),
            ("{ }", "{}"),
            ("[ a : string , b ? : number ]", "[string, number | undefined]"),
            ("( ... rest : number [ ] ) => number", "(...rest: number[]) => number"),
            ("( x : unknown ) => asserts x", "(x: unknown) => void"),
        ] {
            assert_eq!(printed(source), expected, "{source}");
        }
    }

    #[test]
    fn what_needs_full_checking_is_not_known() {
        for source in ["typeof value", "{ [ K in keyof T ] : T [ K ] }", "string number"] {
            assert!(!parse(source.split_whitespace().map(str::to_owned).collect()).is_known(), "{source}");
        }
        assert!(!parse(Vec::new()).is_known());
    }
}
