//! The outline of a written type that the type parser does not read, such as one with `keyof`, a
//! mapped or a conditional type: enough to tell whether it may be `any`. The outline is a type: a
//! conditional is the union of its two branches, what can never be `any` (a mapped, literal, tuple,
//! array or function type, `keyof`) is an empty object, a generic name keeps its place with
//! arguments that are not read, and what cannot be told is unknown.

use super::model::{PRIMITIVES, TsType};
use super::parse::TypeReader;
use super::read::sigs::annotated;
use super::tree::{TokenCursor, child, leaves};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The names whose type arguments say what a function gives, so they are outlined too.
const OUTLINED: [&str; 9] = ["Promise", "PromiseLike", "Generator", "AsyncGenerator", "Iterator", "Iterable", "IterableIterator", "AsyncIterable", "AsyncIterableIterator"];

const OPENERS: [&str; 5] = ["<", "(", "[", "{", "${"];
const CLOSERS: [&str; 4] = [">", ")", "]", "}"];
const TEMPLATE_QUOTE: &str = "`";

/// The type of an annotation: as the parser reads it, else its outline.
pub fn of_annotation(annotation: &SyntaxNode) -> TsType {
    match annotated(Some(annotation)) {
        TsType::Unknown => child(annotation, "type_").map_or(TsType::Unknown, |ty| outline(leaves(ty))),
        read => read,
    }
}

/// The outline of the type that `tokens` spell.
pub fn outline(tokens: Vec<String>) -> TsType {
    let mut reader = Outline { cursor: TokenCursor::new(tokens) };
    let ty = reader.ty();
    if reader.cursor.has_failed() || !reader.cursor.is_finished() { TsType::Unknown } else { ty }
}

/// Whether an outline is certainly neither `any` nor `unknown`, whatever its names resolve to.
pub fn is_never_untyped(ty: &TsType) -> bool {
    match ty {
        TsType::Union(parts) => parts.iter().all(is_never_untyped),
        TsType::Inter(parts) => parts.iter().all(is_never_any) && parts.iter().any(is_never_untyped),
        TsType::Named(name, _, _) => name != "any" && name != "unknown" && is_keyword(name),
        TsType::Unknown | TsType::Typeof(..) => false,
        TsType::Arr(_) | TsType::Tuple(_) | TsType::Fn(_) | TsType::Obj(_) => true,
    }
}

fn is_never_any(ty: &TsType) -> bool {
    match ty {
        TsType::Union(parts) => parts.iter().all(is_never_any),
        TsType::Named(name, _, _) if name == "unknown" => true,
        _ => is_never_untyped(ty),
    }
}

/// Whether `name` needs no declaration: a primitive, a keyword type or a literal.
fn is_keyword(name: &str) -> bool {
    PRIMITIVES.contains(&name)
        || matches!(name, "never" | "object" | "true" | "false" | "this")
        || name.starts_with(['"', '\''])
        || super::literals::starts_number(name)
}

/// A type that is never `any`.
fn never_any() -> TsType {
    TsType::Obj(Vec::new())
}

struct Outline {
    cursor: TokenCursor,
}

impl TypeReader for Outline {
    fn cursor(&mut self) -> &mut TokenCursor {
        &mut self.cursor
    }

    /// An array of a type is never `any`; an element read by an index may be.
    fn postfix(&mut self) -> TsType {
        let mut current = self.primary();
        while !self.cursor.has_failed() && self.cursor.at("[") {
            current = if self.cursor.peek(1) == "]" { never_any() } else { TsType::Unknown };
            self.group();
        }
        current
    }
}

impl Outline {
    fn ty(&mut self) -> TsType {
        let checked = self.union();
        if !self.cursor.accept("extends") {
            return checked;
        }
        self.union();
        self.cursor.require("?");
        let first = self.ty();
        self.cursor.require(":");
        TsType::Union(vec![first, self.ty()])
    }

    fn primary(&mut self) -> TsType {
        match self.cursor.peek(0) {
            "keyof" | "readonly" | "unique" => {
                self.cursor.skip(1);
                self.postfix();
                never_any()
            }
            "typeof" | "infer" | "import" => self.untold(),
            "asserts" => {
                while self.cursor.is_open() {
                    self.group();
                }
                never_any()
            }
            "abstract" | "new" => {
                self.cursor.accept("abstract");
                self.cursor.accept("new");
                self.function()
            }
            "<" => self.function(),
            "(" if self.cursor.is_function_ahead() => self.function(),
            "(" => {
                self.cursor.skip(1);
                let inner = self.ty();
                self.cursor.require(")");
                inner
            }
            "{" | "[" | TEMPLATE_QUOTE => {
                self.group();
                never_any()
            }
            "-" => {
                self.cursor.skip(2);
                never_any()
            }
            _ => self.named(),
        }
    }

    /// `typeof x`, `infer X` or `import("x").Y`: the word and the name or group after it.
    fn untold(&mut self) -> TsType {
        self.cursor.skip(1);
        self.group();
        while !self.cursor.has_failed() && (self.cursor.at(".") || self.cursor.at("<")) {
            self.cursor.accept(".");
            self.group();
        }
        TsType::Unknown
    }

    /// A function or constructor type, which is never `any` whatever it takes and gives.
    fn function(&mut self) -> TsType {
        if self.cursor.at("<") {
            self.group();
        }
        self.group();
        self.cursor.require("=>");
        self.ty();
        never_any()
    }

    fn named(&mut self) -> TsType {
        let mut name = self.cursor.take();
        if name.is_empty() || super::tree::is_punctuation(&name) {
            return self.cursor.fail();
        }
        while self.cursor.at(".") && !self.cursor.peek(1).is_empty() {
            name.push('.');
            name.push_str(self.cursor.peek(1));
            self.cursor.skip(2);
        }
        let outlined = OUTLINED.contains(&name.as_str());
        TsType::named_with(name, self.arguments(outlined))
    }

    /// The type arguments, each outlined or only passed over.
    fn arguments(&mut self, outlined: bool) -> Vec<TsType> {
        let mut found = Vec::new();
        if !self.cursor.accept("<") {
            return found;
        }
        while !self.cursor.has_failed() && !self.cursor.at(">") {
            if outlined {
                found.push(self.ty());
            } else {
                while !self.cursor.has_failed() && !self.cursor.at(",") && !self.cursor.at(">") {
                    self.group();
                }
                found.push(TsType::Unknown);
            }
            if !self.cursor.at(">") {
                self.cursor.require(",");
            }
        }
        self.cursor.require(">");
        found
    }

    /// Passes over one token, or over a bracket or a template with all that it holds.
    fn group(&mut self) {
        if !self.cursor.is_open() {
            self.cursor.fail();
            return;
        }
        let token = self.cursor.take();
        if token == TEMPLATE_QUOTE {
            self.template();
        } else if OPENERS.contains(&token.as_str()) {
            while !self.cursor.has_failed() && !CLOSERS.contains(&self.cursor.peek(0)) {
                self.group();
            }
            self.cursor.skip(1);
        }
    }

    /// Passes over the rest of a template literal type, whose text may be any character.
    fn template(&mut self) {
        while self.cursor.is_open() && !self.cursor.at(TEMPLATE_QUOTE) {
            if self.cursor.at("${") {
                self.group();
            } else {
                self.cursor.skip(1);
            }
        }
        self.cursor.require(TEMPLATE_QUOTE);
    }
}
