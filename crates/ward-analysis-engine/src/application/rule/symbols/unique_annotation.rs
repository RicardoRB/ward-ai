//! The constraint `unique-annotation-value` of `ward-architecture.toml`: the value of an annotation
//! attribute is used by at most one selected class (JPA: every table is mapped by one entity).
//!
//! Java and Kotlin sources are read with a small lexer, not a parser: the engine sits before the
//! frontends, and the constraint needs only class names, annotation arguments and string
//! constants.

use crate::domain::rule::architecture::{ArchitectureRule, Bindings, UniqueAnnotation};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::SourceUnit;

type Finding = (String, (usize, usize), String);
const MAX_DEPTH: usize = 8;
/// The quotes that open a raw string.
const RAW_STRING_QUOTES: usize = 3;
/// The hexadecimal digits of a `\u` escape, and their radix.
const UNICODE_ESCAPE_DIGITS: usize = 4;
const HEX_RADIX: u32 = 16;
/// How many tokens before a declaration are read for its modifiers.
const MODIFIER_WINDOW: usize = 5;
/// Tokens a `val NAME: String` declaration spans before the `=`, and where its name sits among them.
const TYPED_VAL_TOKENS: usize = 4;
const TYPED_VAL_NAME_BACK: usize = 3;

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Ident(String),
    /// A string literal; none when it holds a Kotlin template.
    Str(Option<String>),
    Punct(char),
}

#[derive(Debug, Clone)]
struct Token {
    tok: Tok,
    line: usize,
    column: usize,
}

struct Lexer {
    chars: Vec<char>,
    at: usize,
    line: usize,
    column: usize,
    kotlin: bool,
    out: Vec<Token>,
}

impl Lexer {
    fn peek(&self, ahead: usize) -> Option<char> {
        self.chars.get(self.at + ahead).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek(0)?;
        self.at += 1;
        if c == '\n' {
            self.line += 1;
            self.column = 1;
        } else {
            self.column += 1;
        }
        Some(c)
    }

    fn run(mut self) -> Vec<Token> {
        while let Some(c) = self.peek(0) {
            let (line, column) = (self.line, self.column);
            if c.is_whitespace() {
                self.bump();
            } else if c == '/' && self.peek(1) == Some('/') {
                while self.peek(0).is_some_and(|next| next != '\n') {
                    self.bump();
                }
            } else if c == '/' && self.peek(1) == Some('*') {
                self.block_comment();
            } else if c == '"' {
                let value = self.string();
                self.out.push(Token { tok: Tok::Str(value), line, column });
            } else if c == '\'' {
                self.character();
            } else if is_ident_char(c) || c == '`' {
                let name = self.ident();
                self.out.push(Token { tok: Tok::Ident(name), line, column });
            } else {
                self.bump();
                self.out.push(Token { tok: Tok::Punct(c), line, column });
            }
        }
        self.out
    }

    fn block_comment(&mut self) {
        self.bump();
        self.bump();
        while let Some(c) = self.bump() {
            if c == '*' && self.peek(0) == Some('/') {
                self.bump();
                return;
            }
        }
    }

    fn character(&mut self) {
        self.bump();
        while let Some(c) = self.bump() {
            match c {
                '\\' => {
                    self.bump();
                }
                '\'' | '\n' => return,
                _ => {}
            }
        }
    }

    fn ident(&mut self) -> String {
        let quoted = self.peek(0) == Some('`');
        if quoted {
            self.bump();
        }
        let mut name = String::new();
        while let Some(c) = self.peek(0).filter(|c| if quoted { *c != '`' && *c != '\n' } else { is_ident_char(*c) }) {
            name.push(c);
            self.bump();
        }
        if quoted {
            self.bump();
        }
        name
    }

    fn string(&mut self) -> Option<String> {
        let raw = self.peek(1) == Some('"') && self.peek(2) == Some('"');
        for _ in 0..if raw { RAW_STRING_QUOTES } else { 1 } {
            self.bump();
        }
        let mut value = String::new();
        let mut literal = true;
        while let Some(c) = self.bump() {
            if raw && c == '"' && self.peek(0) == Some('"') && self.peek(1) == Some('"') {
                self.bump();
                self.bump();
                break;
            }
            if !raw && (c == '"' || c == '\n') {
                break;
            }
            if self.kotlin && c == '$' && self.peek(0).is_some_and(|next| next == '{' || next.is_alphabetic() || next == '_') {
                literal = false;
            }
            if c == '\\' && !raw {
                value.push(self.escape());
            } else {
                value.push(c);
            }
        }
        literal.then_some(value)
    }

    fn escape(&mut self) -> char {
        match self.bump() {
            Some('n') => '\n',
            Some('t') => '\t',
            Some('r') => '\r',
            Some('u') => {
                let digits: String = (0..UNICODE_ESCAPE_DIGITS).filter_map(|_| self.bump()).collect();
                u32::from_str_radix(&digits, HEX_RADIX).ok().and_then(char::from_u32).unwrap_or('?')
            }
            Some(other) => other,
            None => '\\',
        }
    }
}

fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

fn lex(text: &str, kotlin: bool) -> Vec<Token> {
    Lexer { chars: text.chars().collect(), at: 0, line: 1, column: 1, kotlin, out: Vec::new() }.run()
}

#[derive(Debug, Clone)]
struct AnnotationFact {
    name: String,
    args: BTreeMap<String, Vec<Tok>>,
}

#[derive(Debug, Clone)]
struct ClassFact {
    name: String,
    line: usize,
    column: usize,
    annotations: Vec<AnnotationFact>,
}

impl ClassFact {
    fn annotation(&self, name: &str) -> Option<&AnnotationFact> {
        self.annotations.iter().find(|annotation| annotation.name == name)
    }
}

#[derive(Debug, Default)]
struct FileFacts {
    classes: Vec<ClassFact>,
    /// (class, name, expression) of each string constant.
    constants: Vec<(String, String, Vec<Tok>)>,
    /// (class, member) of each import.
    imports: Vec<(String, String)>,
}

struct Scope {
    name: String,
    depth: usize,
    interface: bool,
}

struct Scanner<'a> {
    toks: &'a [Token],
    at: usize,
    depth: usize,
    parens: usize,
    scopes: Vec<Scope>,
    pending: Option<(String, bool)>,
    annotations: Vec<AnnotationFact>,
    facts: FileFacts,
}

const CANCEL_PENDING: [&str; 8] = ["fun", "val", "var", "class", "object", "interface", "typealias", "import"];

fn scan(toks: &[Token]) -> FileFacts {
    let mut scanner = Scanner { toks, at: 0, depth: 0, parens: 0, scopes: Vec::new(), pending: None, annotations: Vec::new(), facts: FileFacts::default() };
    while scanner.at < toks.len() {
        scanner.step();
    }
    scanner.facts
}

// Reading tokens.
impl Scanner<'_> {
    fn tok(&self, at: usize) -> Option<&Tok> {
        self.toks.get(at).map(|token| &token.tok)
    }

    fn ident(&self, at: usize) -> Option<&str> {
        match self.tok(at) {
            Some(Tok::Ident(name)) => Some(name),
            _ => None,
        }
    }

    fn punct(&self, at: usize, c: char) -> bool {
        self.tok(at) == Some(&Tok::Punct(c))
    }

    fn step(&mut self) {
        match self.tok(self.at).cloned() {
            Some(Tok::Punct('@')) => self.annotation(),
            Some(Tok::Punct('{')) => self.open(),
            Some(Tok::Punct('}')) => self.close(),
            Some(Tok::Punct(';')) => {
                self.annotations.clear();
                self.pending = None;
                self.at += 1;
            }
            Some(Tok::Punct('(')) => self.paren(1),
            Some(Tok::Punct(')')) => self.paren(-1),
            Some(Tok::Punct('=')) => self.constant(),
            Some(Tok::Ident(word)) => self.word(&word),
            _ => self.at += 1,
        }
    }

    fn paren(&mut self, change: isize) {
        self.parens = self.parens.saturating_add_signed(change);
        self.at += 1;
    }

    fn open(&mut self) {
        self.depth += 1;
        if let Some((name, interface)) = self.pending.take() {
            self.scopes.push(Scope { name, depth: self.depth, interface });
        }
        self.annotations.clear();
        self.at += 1;
    }

    fn close(&mut self) {
        while self.scopes.last().is_some_and(|scope| scope.depth >= self.depth) {
            self.scopes.pop();
        }
        self.depth = self.depth.saturating_sub(1);
        self.annotations.clear();
        self.at += 1;
    }

    fn word(&mut self, word: &str) {
        if self.parens == 0 && CANCEL_PENDING.contains(&word) && self.pending.is_some() {
            self.pending = None;
        }
        match word {
            "class" | "interface" | "enum" | "record" | "object" => self.type_declaration(word),
            "import" => self.import(),
            _ => self.at += 1,
        }
    }
}

// Reading declarations, annotations and constants.
impl Scanner<'_> {
    fn type_declaration(&mut self, keyword: &str) {
        let after_dot = self.at > 0 && (self.punct(self.at - 1, '.') || self.punct(self.at - 1, ':'));
        let Some(name) = self.ident(self.at + 1).map(str::to_owned) else {
            if keyword == "object" && self.at > 0 && self.ident(self.at - 1) == Some("companion") {
                self.pending = self.scopes.last().map(|scope| (scope.name.clone(), false));
            }
            self.at += 1;
            return;
        };
        let is_type = !after_dot && (keyword != "record" || self.punct(self.at + 2, '(') || self.punct(self.at + 2, '<')) && !(keyword == "enum" && name == "class");
        if !is_type {
            self.at += 1;
            return;
        }
        let token = &self.toks[self.at + 1];
        self.facts.classes.push(ClassFact { name: name.clone(), line: token.line, column: token.column, annotations: std::mem::take(&mut self.annotations) });
        self.pending = Some((name, keyword == "interface"));
        self.at += 2;
    }

    fn annotation(&mut self) {
        if self.parens == 0 {
            self.pending = None;
        }
        self.at += 1;
        if self.ident(self.at) == Some("interface") {
            return;
        }
        if self.ident(self.at).is_some() && self.punct(self.at + 1, ':') {
            self.at += 2;
        }
        let mut name = None;
        while let Some(part) = self.ident(self.at).map(str::to_owned) {
            name = Some(part);
            self.at += 1;
            if self.punct(self.at, '.') && self.ident(self.at + 1).is_some() {
                self.at += 1;
            } else {
                break;
            }
        }
        let args = if self.punct(self.at, '(') { self.arguments() } else { BTreeMap::new() };
        if let Some(name) = name.filter(|_| self.parens == 0) {
            self.annotations.push(AnnotationFact { name, args });
        }
    }

    /// The arguments of the annotation at `(`, by attribute; `value` for an unnamed one.
    fn arguments(&mut self) -> BTreeMap<String, Vec<Tok>> {
        let start = self.at + 1;
        let mut nesting = 0_usize;
        let mut end = self.toks.len();
        for (offset, token) in self.toks[self.at..].iter().enumerate() {
            match token.tok {
                Tok::Punct('(' | '[' | '{') => nesting += 1,
                Tok::Punct(')' | ']' | '}') => {
                    nesting -= 1;
                    if nesting == 0 {
                        end = self.at + offset;
                        break;
                    }
                }
                _ => {}
            }
        }
        self.at = (end + 1).min(self.toks.len());
        split_arguments(&self.toks[start..end.max(start)])
    }

    fn constant(&mut self) {
        let at = self.at;
        self.at += 1;
        if self.punct(at + 1, '=') || (at > 0 && ['=', '!', '<', '>'].iter().any(|c| self.punct(at - 1, *c))) {
            return;
        }
        let Some((name, declaration)) = self.constant_name(at) else { return };
        let interface = self.scopes.last().is_some_and(|scope| scope.interface);
        let modifiers = self.toks[declaration.saturating_sub(MODIFIER_WINDOW)..declaration]
            .iter()
            .rev()
            .take_while(|token| !matches!(token.tok, Tok::Punct(';' | '{' | '}')))
            .any(|token| matches!(&token.tok, Tok::Ident(word) if word == "final" || word == "const"));
        if !(modifiers || interface) {
            return;
        }
        let class = self.scopes.last().map(|scope| scope.name.clone()).unwrap_or_default();
        let expr = self.expression(at + 1);
        self.facts.constants.push((class, name, expr));
    }

    /// The constant name before the `=` at `equals` and where its declaration starts: `String NAME`,
    /// `val NAME` or `val NAME: String`.
    fn constant_name(&self, equals: usize) -> Option<(String, usize)> {
        let before = |back: usize| equals.checked_sub(back).and_then(|at| self.ident(at));
        if before(2) == Some("String") {
            return before(1).map(|name| (name.to_owned(), equals - 2));
        }
        if before(2) == Some("val") {
            return before(1).map(|name| (name.to_owned(), equals - 2));
        }
        if before(1) == Some("String") && equals >= TYPED_VAL_TOKENS && self.punct(equals - 2, ':') && before(TYPED_VAL_TOKENS) == Some("val") {
            return before(TYPED_VAL_NAME_BACK).map(|name| (name.to_owned(), equals - TYPED_VAL_TOKENS));
        }
        None
    }

    /// The operands and `+` of a constant expression from `from`.
    fn expression(&self, from: usize) -> Vec<Tok> {
        let mut expr = Vec::new();
        let mut at = from;
        loop {
            match self.tok(at) {
                Some(Tok::Str(value)) => {
                    expr.push(Tok::Str(value.clone()));
                    at += 1;
                }
                Some(Tok::Ident(_)) => {
                    while let Some(part) = self.tok(at).filter(|tok| matches!(tok, Tok::Ident(_))) {
                        expr.push(part.clone());
                        at += 1;
                        if self.punct(at, '.') {
                            expr.push(Tok::Punct('.'));
                            at += 1;
                        }
                    }
                }
                _ => return expr,
            }
            if self.punct(at, '+') {
                expr.push(Tok::Punct('+'));
                at += 1;
            } else {
                return expr;
            }
        }
    }

    fn import(&mut self) {
        let mut path: Vec<String> = Vec::new();
        let mut at = self.at + 1;
        if self.ident(at) == Some("static") {
            at += 1;
        }
        while let Some(part) = self.ident(at) {
            path.push(part.to_owned());
            at += 1;
            if self.punct(at, '.') {
                at += 1;
            } else {
                break;
            }
        }
        if let [.., class, member] = &path[..] {
            self.facts.imports.push((class.clone(), member.clone()));
        }
        self.at = (self.at + 1).max(at);
    }
}

fn split_arguments(toks: &[Token]) -> BTreeMap<String, Vec<Tok>> {
    let mut args = BTreeMap::new();
    let mut nesting = 0_usize;
    let mut current: Vec<Tok> = Vec::new();
    for token in toks.iter().map(|token| &token.tok).chain(std::iter::once(&Tok::Punct(','))) {
        match token {
            Tok::Punct('(' | '[' | '{') => nesting += 1,
            Tok::Punct(')' | ']' | '}') => nesting = nesting.saturating_sub(1),
            _ => {}
        }
        if *token == Tok::Punct(',') && nesting == 0 {
            if !current.is_empty() {
                let (name, expr) = match &current[..] {
                    [Tok::Ident(name), Tok::Punct('='), rest @ ..] => (name.clone(), rest.to_vec()),
                    all => ("value".to_owned(), all.to_vec()),
                };
                args.insert(name, expr);
            }
            current.clear();
        } else {
            current.push(token.clone());
        }
    }
    args
}

/// The constants of the project, by file, with the facts of each file.
struct Project {
    files: BTreeMap<String, FileFacts>,
}

impl Project {
    fn constants(&self, class: Option<&str>, name: &str) -> Vec<(&str, &[Tok])> {
        self.files
            .iter()
            .flat_map(|(path, facts)| facts.constants.iter().filter(|(owner, constant, _)| constant == name && class.is_none_or(|class| owner == class)).map(move |(_, _, expr)| (path.as_str(), expr.as_slice())))
            .collect()
    }

    /// The value of the expression written in `file`: none when it is not a compile-time constant
    /// of the project.
    fn eval(&self, file: &str, expr: &[Tok], depth: usize) -> Option<String> {
        if depth > MAX_DEPTH || expr.is_empty() {
            return None;
        }
        let mut value = String::new();
        for operand in expr.split(|tok| *tok == Tok::Punct('+')) {
            value += &self.operand(file, operand, depth)?;
        }
        Some(value)
    }

    fn operand(&self, file: &str, operand: &[Tok], depth: usize) -> Option<String> {
        if let [Tok::Str(value)] = operand {
            return value.clone();
        }
        let names: Vec<&str> = operand.iter().filter_map(|tok| if let Tok::Ident(name) = tok { Some(name.as_str()) } else { None }).collect();
        let (name, class) = match names[..] {
            [] => return None,
            [name] => (name, self.imported_class(file, name)),
            [.., class, name] => (name, Some(class.to_owned())),
        };
        let found = match &class {
            Some(class) => self.constants(Some(class), name),
            None => self.constants(None, name).into_iter().filter(|(path, _)| *path == file).collect(),
        };
        let mut values = found.into_iter().map(|(path, expr)| self.eval(path, expr, depth + 1));
        let first = values.next()??;
        values.all(|value| value.as_deref() == Some(first.as_str())).then_some(first)
    }

    fn imported_class(&self, file: &str, name: &str) -> Option<String> {
        self.files.get(file)?.imports.iter().find(|(_, member)| member == name).map(|(class, _)| class.clone())
    }
}

/// How a class is identified by the annotation value.
enum Key {
    Value(String),
    Unknown,
}

fn key(project: &Project, file: &str, class: &ClassFact, spec: &UniqueAnnotation) -> Option<Key> {
    let own = class.annotation(&spec.annotation);
    if own.is_none() && spec.requires.is_none() {
        return None;
    }
    if spec.requires.as_deref().is_some_and(|required| class.annotation(required).is_none()) {
        return None;
    }
    let default = || spec.default_class_name.then(|| Key::Value(class.name.clone()));
    let Some(expr) = own.and_then(|annotation| annotation.args.get(&spec.attribute)) else { return default() };
    match project.eval(file, expr, 0) {
        Some(value) if value.is_empty() => default(),
        Some(value) => Some(Key::Value(value)),
        None => Some(Key::Unknown),
    }
}

/// The findings of `rule` over the Java and Kotlin sources of `units` that its selector selects.
pub(super) fn findings(rule: &ArchitectureRule, spec: &UniqueAnnotation, units: &[SourceUnit]) -> Vec<Finding> {
    let files: BTreeMap<String, FileFacts> = units
        .iter()
        .filter(|unit| unit.path().ends_with(".java") || unit.path().ends_with(".kt"))
        .map(|unit| (unit.path().to_owned(), scan(&lex(unit.text(), unit.path().ends_with(".kt")))))
        .collect();
    let project = Project { files };
    let mut used: BTreeMap<String, Vec<(&str, &ClassFact)>> = BTreeMap::new();
    let mut found = Vec::new();
    for (path, facts) in project.files.iter().filter(|(path, _)| rule.select.matches(path)) {
        for class in &facts.classes {
            match key(&project, path, class, spec) {
                Some(Key::Value(value)) => used.entry(value).or_default().push((path, class)),
                Some(Key::Unknown) => found.push((path.clone(), (class.line, class.column), rule.message(&unknown(spec, class), &rule.select.captured(path).unwrap_or_default()))),
                None => {}
            }
        }
    }
    for (value, classes) in used.iter().filter(|(_, classes)| classes.len() > 1) {
        let names: Vec<String> = classes.iter().map(|(path, class)| format!("{} ({path})", class.name)).collect();
        let message = rule.message(&format!("@{}({}) value \"{value}\" is used by {} classes: {}", spec.annotation, spec.attribute, classes.len(), names.join(", ")), &Bindings::new());
        found.extend(classes.iter().map(|(path, class)| ((*path).to_owned(), (class.line, class.column), message.clone())));
    }
    found
}

fn unknown(spec: &UniqueAnnotation, class: &ClassFact) -> String {
    format!("the value of @{}({}) of {} is not a literal or a constant of the project, so its uniqueness is unknown", spec.annotation, spec.attribute, class.name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::rule::architecture::{ArchitectureSelector, ConstraintKind, ConstraintValue};
    use ward_analysis_api::domain::ir::AnalysisLanguage;

    fn spec(requires: Option<&str>, default: bool) -> UniqueAnnotation {
        UniqueAnnotation { annotation: "Table".to_owned(), attribute: "name".to_owned(), requires: requires.map(str::to_owned), default_class_name: default }
    }

    fn run(spec: UniqueAnnotation, files: &[(&str, &str)]) -> Vec<String> {
        let select = ArchitectureSelector::new(vec!["**".to_owned()], Vec::new(), Vec::new(), Vec::new()).unwrap();
        let rule = ArchitectureRule { name: "one-entity-per-table".to_owned(), select, kind: ConstraintKind::UniqueAnnotationValue, value: ConstraintValue::UniqueAnnotation(spec.clone()), because: "a table has one owner".to_owned(), allow_empty: false };
        let units: Vec<SourceUnit> = files.iter().map(|(path, text)| SourceUnit::new(*path, if path.ends_with(".kt") { AnalysisLanguage::Kotlin } else { AnalysisLanguage::Java }, *text).unwrap()).collect();
        findings(&rule, &spec, &units).into_iter().map(|(file, (line, _), message)| format!("{file}:{line} {message}")).collect()
    }

    fn jpa() -> UniqueAnnotation {
        spec(Some("Entity"), true)
    }

    #[test]
    fn a_backslash_in_a_string_reads_as_the_character_it_escapes() {
        let escaped = |text: &str| Lexer { chars: text.chars().collect(), at: 0, line: 1, column: 1, kotlin: false, out: Vec::new() }.escape();
        assert_eq!(["n", "t", "r", "u0061", "u00zz", "q", ""].map(escaped), ['\n', '\t', '\r', 'a', '?', 'q', '\\']);
    }

    #[test]
    fn two_entities_of_one_table_are_both_reported_with_the_table() {
        let found = run(
            jpa(),
            &[
                ("a/ClickJpaEntity.java", "import jakarta.persistence.*;\n@Entity @Table(name = \"click\") class ClickJpaEntity { }"),
                ("b/ClickStatsEntity.java", "import javax.persistence.Entity;\nimport javax.persistence.Table;\n@Entity\n@Table(name = \"click\")\npublic class ClickStatsEntity { }"),
            ],
        );
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found.iter().all(|line| line.contains("value \"click\"") && line.contains("ClickJpaEntity") && line.contains("ClickStatsEntity")), "{found:?}");
        assert!(found[0].starts_with("a/ClickJpaEntity.java:2") && found[1].starts_with("b/ClickStatsEntity.java:5"), "{found:?}");
    }

    #[test]
    fn distinct_tables_and_non_entities_are_not_reported() {
        let found = run(
            jpa(),
            &[("A.java", "@Entity @Table(name = \"a\") class A {}"), ("B.java", "@Entity @Table(name = \"b\") class B {}"), ("C.java", "@Table(name = \"a\") class C {}")],
        );
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn an_entity_without_table_or_name_is_identified_by_its_class_name() {
        let found = run(jpa(), &[("a/Order.java", "@Entity class Order {}"), ("b/Order.java", "@Entity @Table(schema = \"s\") class Order {}"), ("c/Other.java", "@Entity @Table(name = \"Order\") class Other {}"), ("d/Fine.java", "@Entity class Fine {}")]);
        assert_eq!(found.len(), 3, "{found:?}");
        assert!(found.iter().all(|line| line.contains("value \"Order\"")), "{found:?}");
    }

    #[test]
    fn a_constant_of_the_project_is_resolved_in_every_spelling() {
        let found = run(
            jpa(),
            &[
                ("Names.java", "class Names { static final String CLICK = \"cl\" + \"ick\"; public static final String ALIAS = CLICK; }"),
                ("A.java", "import static x.Names.ALIAS;\n@Entity @Table(name = Names.CLICK) class A {}"),
                ("B.java", "@Entity @Table(name = x.Names.ALIAS) class B {}"),
                ("C.java", "@Entity @Table(name = LOCAL) class C { static final String LOCAL = \"click\"; }\n@Entity @Table(name = \"click\") class D {}"),
            ],
        );
        assert_eq!(found.len(), 4, "{found:?}");
        assert!(found.iter().all(|line| line.contains("value \"click\"")), "{found:?}");
    }

    #[test]
    fn a_value_that_is_not_a_project_constant_is_reported_as_unknown() {
        let found = run(jpa(), &[("A.java", "@Entity @Table(name = Missing.T) class A {}"), ("B.java", "@Entity @Table(name = prefix() + \"x\") class B {}"), ("C.java", "@Entity @Table(name = \"ok\") class C {}")]);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found.iter().all(|line| line.contains("uniqueness is unknown")), "{found:?}");
    }

    #[test]
    fn kotlin_entities_and_constants_are_read() {
        let found = run(
            jpa(),
            &[
                ("Tables.kt", "object Tables { const val CLICK: String = \"click\" }"),
                ("A.kt", "@Entity\n@Table(name = Tables.CLICK)\nclass A(@Id val id: Long)"),
                ("B.kt", "@Entity\n@javax.persistence.Table(name = \"click\")\ndata class B(val id: Long)\n\nfun f() { val x = 1 }"),
                ("C.kt", "@Entity @Table(name = \"c_$suffix\") class C"),
            ],
        );
        assert_eq!(found.len(), 3, "{found:?}");
        assert!(found.iter().any(|line| line.starts_with("C.kt") && line.contains("unknown")), "{found:?}");
        assert_eq!(found.iter().filter(|line| line.contains("value \"click\"")).count(), 2, "{found:?}");
    }

    #[test]
    fn without_a_required_annotation_the_annotation_itself_selects_the_classes() {
        let found = run(spec(None, false), &[("A.java", "@Table(name = \"t\") class A {}"), ("B.java", "@Table(name = \"t\") class B {}"), ("C.java", "class C {}")]);
        assert_eq!(found.len(), 2, "{found:?}");
    }

    #[test]
    fn comments_strings_and_member_annotations_do_not_count() {
        let found = run(
            jpa(),
            &[
                ("A.java", "// @Entity @Table(name = \"t\") class Z {}\n/* @Entity */\nclass A { String s = \"@Entity class\"; @Table(name = \"t\") void f() {} }"),
                ("B.java", "@Entity @Table(name = \"t\") class B { Class<?> c = B.class; }"),
            ],
        );
        assert!(found.is_empty(), "{found:?}");
    }
}
