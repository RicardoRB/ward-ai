//! The module references and the exported names of one file, read from its tokens. The token order
//! is used rather than the tree shape, because the grammar's import and export rules do not cover
//! every form (type-only imports, export lists) and the tokens are exact for every form.

use super::tokens::{IDENTIFIER, STRING, Tokens, signed, unquote};
use crate::domain::syntax::{leaf_text, leaves};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The offset of `)` from the `(` of a call with one string argument.
const CLOSE_PAREN_OFFSET: isize = 2;

/// The prefix of the export name a star re-export (`export * from "m"`) adds, followed by `m`.
pub const STAR_EXPORT: &str = "*:";
const IMPORT: &str = "import";
const EXPORT: &str = "export";
const AS: &str = "as";
const DEFAULT: &str = "default";
const DOT: &str = ".";
const MODULE: &str = "module";
const EXPORTS: &str = "exports";
const FROM: &str = "from";
const TYPE: &str = "type";
const STAR: &str = "*";
const CLOSE_PAREN: &str = ")";
const OPEN_BRACE: &str = "{";
const CLOSE_BRACE: &str = "}";
const COMMA: &str = ",";
const EQUALS: &str = "=";
const STATIC: &str = "static";
const REQUIRE: &str = "require";
const DYNAMIC: &str = "dynamic";
const SKIPPED_MODIFIERS: [&str; 3] = ["declare", "async", "abstract"];

/// The declaration keywords whose name a top-level declaration binds.
pub(crate) const DECLARATIONS: [&str; 9] = [
    "const",
    "let",
    "var",
    "function",
    "class",
    "interface",
    "type",
    "enum",
    "namespace",
];

/// The kinds of a [`ModuleSpecifier`].
pub const SPECIFIER_KINDS: [&str; 4] = [STATIC, TYPE, REQUIRE, DYNAMIC];

/// A name a file declares or exports, and where it is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    /// The name.
    pub name: String,
    /// Where the name is written.
    pub span: Span,
}

/// A module specifier written in a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleSpecifier {
    /// How the file names it: `static`, `type` (a type-only import or export), `require` or
    /// `dynamic`.
    pub kind: &'static str,
    /// The specifier as written, without quotes.
    pub specifier: String,
    /// Where the specifier is written.
    pub span: Span,
}

/// What the scan of one file found.
#[derive(Debug, Default)]
pub struct ModuleFacts {
    /// The module specifiers, in source order, of every kind.
    pub specifiers: Vec<ModuleSpecifier>,
    /// The exported names, in source order.
    pub exports: Vec<Symbol>,
    /// The keyword that declares each exported declaration, by name, in first-declared order.
    pub kinds: Vec<(String, String)>,
    /// The names that top-level declarations bind, in source order.
    pub declared: Vec<Symbol>,
    /// The exported names assigned as `exports.name` or `module.exports.name`.
    pub common_js: Vec<String>,
}

impl ModuleFacts {
    /// The keyword that declares the exported declaration `name`, if any.
    #[must_use]
    pub fn kind_of(&self, name: &str) -> Option<&str> {
        self.kinds
            .iter()
            .find(|(own, _)| own == name)
            .map(|(_, kind)| kind.as_str())
    }

    fn put_kind(&mut self, name: &str, kind: &str) {
        match self.kinds.iter_mut().find(|(own, _)| own == name) {
            Some(entry) => kind.clone_into(&mut entry.1),
            None => self.kinds.push((name.to_owned(), kind.to_owned())),
        }
    }
}

/// The module references, exports and export kinds of `tree`.
#[must_use]
pub fn scan(tree: &SyntaxNode) -> ModuleFacts {
    let mut scan = ModuleScan {
        tokens: Tokens::of(tree),
        facts: ModuleFacts::default(),
        statement: -1,
    };
    scan.export_lists(tree);
    scan.run();
    let mut facts = scan.facts;
    facts
        .exports
        .sort_by_key(|symbol| symbol.span.start_offset());
    facts
}

struct ModuleScan<'t> {
    tokens: Tokens<'t>,
    facts: ModuleFacts,
    statement: isize,
}

impl ModuleScan<'_> {
    /// Scans every token once, in source order, tracking brace depth for top-level declarations.
    fn run(&mut self) {
        let mut depth = 0_i32;
        for i in 0..signed(self.tokens.len()) {
            if self.tokens.is_punctuation(i, OPEN_BRACE) {
                depth += 1;
            } else if self.tokens.is_punctuation(i, CLOSE_BRACE) {
                depth -= 1;
            }
            self.reference_token(i);
            self.common_js_export(i);
            if depth == 0 {
                self.declaration(i);
            }
        }
    }

    /// Records the name a top-level declaration binds.
    fn declaration(&mut self, i: isize) {
        if DECLARATIONS.contains(&self.tokens.text(i))
            && !self.tokens.is_keyword(i - 1, IMPORT)
            && self.tokens.kind(i + 1) == IDENTIFIER
        {
            self.facts.declared.push(Symbol {
                name: self.tokens.text(i + 1).to_owned(),
                span: self.tokens.span(i + 1),
            });
        }
    }

    fn reference_token(&mut self, i: isize) {
        if self.tokens.is_statement_keyword(i) {
            self.statement = i;
            self.start_statement(i);
        }
        self.scan_call(i);
        self.scan_from(i);
    }

    /// Records a side-effect import, and the names of an export statement.
    fn start_statement(&mut self, i: isize) {
        if self.tokens.is_keyword(i, IMPORT) && self.tokens.kind(i + 1) == STRING {
            self.reference(STATIC, i + 1);
        }
        if self.tokens.is_keyword(i, EXPORT) {
            self.export_declaration(i);
        }
    }

    /// Records `require("x")` and `import("x")`, in any phase, with one string literal argument.
    fn scan_call(&mut self, i: isize) {
        if let Some(open) = self.tokens.call_paren(i)
            && self.tokens.kind(open + 1) == STRING
            && self.tokens.text(open + CLOSE_PAREN_OFFSET) == CLOSE_PAREN
        {
            let kind = if self.tokens.is_keyword(i, REQUIRE) { REQUIRE } else { DYNAMIC };
            self.reference(kind, open + 1);
        }
    }

    /// Records `from "x"` of an import or re-export, and the name a star re-export adds.
    fn scan_from(&mut self, i: isize) {
        if self.statement < 0
            || !self.tokens.is_keyword(i, FROM)
            || self.tokens.kind(i + 1) != STRING
        {
            return;
        }
        let statement = self.statement;
        let kind = if self.is_type_only(statement) { TYPE } else { STATIC };
        self.reference(kind, i + 1);
        if let Some(star) = self.star_at(statement)
            && self.tokens.is_keyword(statement, EXPORT)
        {
            self.star(star, &unquote(self.tokens.text(i + 1)));
        }
    }

    /// Whether the statement at `at` is `import type` or `export type`, not a binding named `type`.
    fn is_type_only(&self, at: isize) -> bool {
        let next = self.tokens.text(at + 2);
        self.tokens.is_keyword(at + 1, TYPE) && next != FROM && next != COMMA && next != EQUALS
    }
}

/// Reading exports and references.
impl ModuleScan<'_> {
    fn export(&mut self, name: &str, span: Span) {
        self.facts.exports.push(Symbol {
            name: name.to_owned(),
            span,
        });
    }

    /// Adds the exported name of each item of an export list, read from the syntax tree.
    fn export_lists(&mut self, node: &SyntaxNode) {
        if node.kind == "exportModuleItems" {
            for item in node.children.iter().filter(|c| c.kind == "exportAliasName") {
                self.exported_name(item);
            }
        }
        for child in &node.children {
            self.export_lists(child);
        }
    }

    /// Adds the last name of an item: its alias when it has one, its name otherwise.
    fn exported_name(&mut self, item: &SyntaxNode) {
        let Some(last) = leaves(item).last().copied() else {
            return;
        };
        // a keyword such as `type` or `string` is a name here; `default` is read from `export default`
        if last.kind == STRING {
            self.export(&unquote(leaf_text(last)), last.span);
        } else if leaf_text(last) != DEFAULT {
            self.export(leaf_text(last), last.span);
        }
    }

    fn reference(&mut self, kind: &'static str, at: isize) {
        self.facts.specifiers.push(ModuleSpecifier {
            kind,
            specifier: unquote(self.tokens.text(at)),
            span: self.tokens.span(at),
        });
    }

    fn star_at(&self, declaration: isize) -> Option<isize> {
        if self.tokens.text(declaration + 1) == STAR {
            return Some(declaration + 1);
        }
        (self.tokens.is_keyword(declaration + 1, TYPE) && self.tokens.text(declaration + 2) == STAR)
            .then_some(declaration + 2)
    }

    /// Records the name a star re-export adds: its namespace, or the `*:` source otherwise.
    fn star(&mut self, star: isize, source: &str) {
        if self.tokens.is_keyword(star + 1, AS) && self.tokens.kind(star + 2) == IDENTIFIER {
            self.export(self.tokens.text(star + 2), self.tokens.span(star + 2));
        } else {
            self.export(&format!("{STAR_EXPORT}{source}"), self.tokens.span(star));
        }
    }

    /// Adds `export default` and the name of an exported declaration.
    fn export_declaration(&mut self, at: isize) {
        if self.tokens.is_keyword(at + 1, DEFAULT) {
            self.export(DEFAULT, self.tokens.span(at + 1));
            return;
        }
        let mut j = at + 1;
        while SKIPPED_MODIFIERS.contains(&self.tokens.text(j)) {
            j += 1;
        }
        let keyword = self.tokens.text(j);
        if DECLARATIONS.contains(&keyword) && self.tokens.kind(j + 1) == IDENTIFIER {
            let name = self.tokens.text(j + 1);
            self.export(name, self.tokens.span(j + 1));
            self.facts.put_kind(name, keyword);
        }
    }

    /// Records `exports.name` and `module.exports.name` as exported names.
    fn common_js_export(&mut self, i: isize) {
        let is_exports = self.tokens.text(i) == EXPORTS;
        let qualified = self.tokens.text(i - 1) == DOT && self.tokens.text(i - 2) == MODULE;
        let bare = is_exports && self.tokens.text(i - 1) != DOT;
        if (bare || qualified && is_exports)
            && self.tokens.text(i + 1) == DOT
            && self.tokens.kind(i + 2) == IDENTIFIER
        {
            self.export(self.tokens.text(i + 2), self.tokens.span(i + 2));
            self.facts.common_js.push(self.tokens.text(i + 2).to_owned());
        }
    }
}
