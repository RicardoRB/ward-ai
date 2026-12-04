//! Shape pass for Java: turns the tree-sitter-java tree into the tree Ward 0.12.x builds from
//! `JavaParser.g4` (every rule level a node), with comments placed the way
//! `SyntaxTreeMapper.commentsBefore` places them: before the outermost node that starts at the
//! token after them.

use crate::python::{Src, Tok, token_span};
use tree_sitter::Node;

pub enum J {
    R(&'static str, Vec<J>),
    T(Tok),
    /// A comment: its start index (code points) and its span.
    C(i64, (usize, usize, usize, usize)),
    /// A rule that matched nothing, with the token after it (ANTLR's start token).
    E(&'static str, Tok),
}

fn r(kind: &'static str, children: Vec<J>) -> J {
    J::R(kind, children)
}

/// Identifiers the Java lexer reads as keyword tokens.
const CONTEXTUAL: &[&str] = &[
    "module",
    "open",
    "requires",
    "exports",
    "opens",
    "to",
    "uses",
    "provides",
    "when",
    "with",
    "transitive",
    "yield",
    "sealed",
    "permits",
    "record",
    "var",
];

const MODIFIER_ONLY: &[&str] = &["native", "synchronized", "transient", "volatile"];

const CLASS_MODIFIERS: &[&str] = &[
    "public",
    "protected",
    "private",
    "static",
    "abstract",
    "final",
    "strictfp",
    "sealed",
    "non-sealed",
    "native",
    "synchronized",
    "transient",
    "volatile",
];

fn ch(n: Node) -> Vec<Node> {
    let mut cursor = n.walk();
    n.children(&mut cursor)
        .filter(|c| !matches!(c.kind(), "line_comment" | "block_comment"))
        .collect()
}

fn is_annotation(n: Node) -> bool {
    matches!(n.kind(), "marker_annotation" | "annotation")
}

fn is_decl(n: Node) -> bool {
    matches!(
        n.kind(),
        "class_declaration"
            | "interface_declaration"
            | "enum_declaration"
            | "record_declaration"
            | "annotation_type_declaration"
    )
}

fn int_kind(text: &str) -> &'static str {
    let t = text.trim_end_matches(['l', 'L']).to_ascii_lowercase();
    if t.starts_with("0x") {
        "HEX_LITERAL"
    } else if t.starts_with("0b") {
        "BINARY_LITERAL"
    } else if t.starts_with('0') && t.len() > 1 {
        "OCT_LITERAL"
    } else {
        "DECIMAL_LITERAL"
    }
}

/// One segment of a dotted type name: the dot before it, its annotations, name and type arguments.
struct Seg<'t> {
    dot: Option<Node<'t>>,
    annos: Vec<Node<'t>>,
    id: Node<'t>,
    targs: Option<Node<'t>>,
}

pub fn shape(root: Node, src: &Src) -> J {
    let mut leaves = Vec::new();
    let mut comments = Vec::new();
    collect(root, &mut leaves, &mut comments);
    let b = B { src, leaves };
    let tree = b.program(root);
    let comments: Vec<J> = comments.iter().map(|&(s, e)| b.comment(s, e)).collect();
    let mut at = 0;
    place(tree, &comments, &mut at)
}

fn collect(n: Node, leaves: &mut Vec<(usize, usize)>, comments: &mut Vec<(usize, usize)>) {
    if matches!(n.kind(), "line_comment" | "block_comment") {
        comments.push((n.start_byte(), n.end_byte()));
        return;
    }
    if n.is_missing() {
        return;
    }
    if n.kind() == "string_literal" || n.child_count() == 0 {
        if n.end_byte() > n.start_byte() {
            leaves.push((n.start_byte(), n.end_byte()));
        }
        return;
    }
    let mut cursor = n.walk();
    for c in n.children(&mut cursor) {
        collect(c, leaves, comments);
    }
}

// ---------------------------------------------------------------------------------------------
// Comment placement, as SyntaxTreeMapper.commentsBefore.

pub(crate) fn first_index(n: &J) -> Option<i64> {
    match n {
        J::T(t) => Some(t.start),
        J::E(_, t) => Some(t.start),
        J::C(..) => None,
        J::R(_, c) => c.iter().find_map(first_index),
    }
}

fn place(n: J, comments: &[J], at: &mut usize) -> J {
    match n {
        J::R(kind, children) => {
            let mut out = Vec::with_capacity(children.len());
            for child in children {
                if let Some(first) = first_index(&child) {
                    while let Some(J::C(start, span)) = comments.get(*at) {
                        if *start >= first {
                            break;
                        }
                        out.push(J::C(*start, *span));
                        *at += 1;
                    }
                }
                out.push(place(child, comments, at));
            }
            J::R(kind, out)
        }
        other => other,
    }
}

// ---------------------------------------------------------------------------------------------
// Rendering.

pub fn render(tree: &J) -> String {
    let mut out = String::new();
    append(tree, 0, &mut out);
    out
}

fn append(n: &J, depth: usize, out: &mut String) {
    let (kind, span) = match n {
        J::T(t) => (t.kind.as_str(), token_span(t)),
        J::C(_, span) => ("comment", *span),
        J::E(kind, t) => (*kind, (t.line, t.col + 1, t.line, t.col + 1)),
        J::R(kind, _) => (*kind, span_of(n)),
    };
    out.push_str(&format!(
        "{}{} {}:{}-{}:{}\n",
        "  ".repeat(depth),
        kind,
        span.0,
        span.1,
        span.2,
        span.3
    ));
    if let J::R(_, children) = n {
        for c in children {
            append(c, depth + 1, out);
        }
    }
}

fn first(n: &J) -> Option<&Tok> {
    match n {
        J::T(t) => Some(t),
        J::R(_, c) => c.iter().find_map(first),
        _ => None,
    }
}

fn last(n: &J) -> Option<&Tok> {
    match n {
        J::T(t) => Some(t),
        J::R(_, c) => c.iter().rev().find_map(last),
        _ => None,
    }
}

fn first_empty(n: &J) -> Option<&Tok> {
    match n {
        J::E(_, t) => Some(t),
        J::R(_, c) => c.iter().find_map(first_empty),
        _ => None,
    }
}

pub(crate) fn span_of(n: &J) -> (usize, usize, usize, usize) {
    let (Some(start), Some(stop)) = (first(n), last(n)) else {
        return first_empty(n).map_or((0, 0, 0, 0), |t| (t.line, t.col + 1, t.line, t.col + 1));
    };
    let zero = (start.line, start.col + 1, start.line, start.col + 1);
    if stop.stop < start.start {
        return zero;
    }
    let end_line = if stop.eof && stop.col == 0 && stop.line > start.line {
        stop.line - 1
    } else {
        stop.line
    };
    let end_col = if end_line == stop.line {
        stop.col + crate::python::width(stop)
    } else {
        1
    };
    if end_line < start.line || (end_line == start.line && end_col < start.col + 1) {
        return zero;
    }
    (start.line, start.col + 1, end_line, end_col)
}

// ---------------------------------------------------------------------------------------------
// Builder.

struct B<'s, 'a> {
    src: &'s Src<'a>,
    leaves: Vec<(usize, usize)>,
}

impl B<'_, '_> {
    fn comment(&self, s: usize, e: usize) -> J {
        // LINE_COMMENT stops before \r; tree-sitter keeps it.
        let text = self.src.text[s..e].trim_end_matches('\r');
        let (line, col) = self.src.pos(s);
        let newlines = text.matches('\n').count();
        let u16len = text.encode_utf16().count();
        let end_col = if newlines == 0 {
            col + u16len
        } else {
            let after = text.rfind('\n').unwrap();
            text[after + 1..].encode_utf16().count().max(1)
        };
        J::C(self.src.u16[s], (line, col + 1, line + newlines, end_col))
    }

    fn eof(&self) -> Tok {
        let len = self.src.text.len();
        let (line, col) = self.src.pos(len);
        Tok {
            kind: "EOF".into(),
            line,
            col,
            start: self.src.u16[len],
            stop: self.src.u16[len] - 1,
            eof: true,
        }
    }

    /// An empty rule whose start token is the first token at or after `byte`.
    fn empty(&self, kind: &'static str, byte: usize) -> J {
        let i = self.leaves.partition_point(|&(s, _)| s < byte);
        let tok = match self.leaves.get(i) {
            Some(&(s, e)) => self.src.tok(String::new(), s, e),
            None => self.eof(),
        };
        J::E(kind, tok)
    }

    fn tk(&self, kind: &str, s: usize, e: usize) -> J {
        J::T(self.src.tok(kind.to_string(), s, e))
    }

    fn t(&self, n: Node) -> J {
        let text = self.src.text(n);
        let kind: String = match n.kind() {
            "identifier" | "type_identifier" => {
                if CONTEXTUAL.contains(&text) || text == "super" || text == "this" {
                    format!("'{text}'")
                } else {
                    "IDENTIFIER".into()
                }
            }
            "underscore_pattern" => "IDENTIFIER".into(),
            "decimal_integer_literal"
            | "hex_integer_literal"
            | "octal_integer_literal"
            | "binary_integer_literal" => int_kind(text).into(),
            "decimal_floating_point_literal" => "FLOAT_LITERAL".into(),
            "hex_floating_point_literal" => "HEX_FLOAT_LITERAL".into(),
            "true" | "false" => "BOOL_LITERAL".into(),
            "character_literal" => "CHAR_LITERAL".into(),
            "string_literal" => if text.starts_with("\"\"\"") {
                "TEXT_BLOCK"
            } else {
                "STRING_LITERAL"
            }
            .into(),
            "null_literal" => "'null'".into(),
            "asterisk" => "'*'".into(),
            _ => format!("'{text}'"),
        };
        J::T(self.src.tok(kind, n.start_byte(), n.end_byte()))
    }

    /// Tokens of a node that ANTLR lexes as several: shift operators and `@interface`.
    fn op(&self, n: Node) -> Vec<J> {
        let (s, e) = (n.start_byte(), n.end_byte());
        match self.src.text(n) {
            "<<" | ">>" | ">>>" => (s..e)
                .map(|i| self.tk(&format!("'{}'", &self.src.text[i..i + 1]), i, i + 1))
                .collect(),
            "@interface" => vec![self.tk("'@'", s, s + 1), self.tk("'interface'", s + 1, e)],
            _ => vec![self.t(n)],
        }
    }

    fn ident(&self, n: Node) -> J {
        r("identifier", vec![self.t(n)])
    }

    // --- names -----------------------------------------------------------------------------

    fn segs<'t>(&self, n: Node<'t>, out: &mut Vec<Seg<'t>>) {
        match n.kind() {
            "scoped_identifier" | "scoped_type_identifier" | "field_access" => {
                let k = ch(n);
                self.segs(k[0], out);
                let mut annos = Vec::new();
                let mut dot = None;
                for &c in &k[1..k.len() - 1] {
                    if c.kind() == "ERROR" {
                        out.push(Seg {
                            dot: dot.take(),
                            annos: Vec::new(),
                            id: ch(c)[0],
                            targs: None,
                        });
                    } else if c.kind() == "." {
                        dot = Some(c);
                    } else if is_annotation(c) {
                        annos.push(c);
                    }
                }
                out.push(Seg {
                    dot,
                    annos,
                    id: k[k.len() - 1],
                    targs: None,
                });
            }
            "generic_type" => {
                let k = ch(n);
                self.segs(k[0], out);
                out.last_mut().unwrap().targs = Some(k[1]);
            }
            // tree-sitter-java 0.23.5 has no `import module`: `module java.base` is an ERROR inside.
            "ERROR" => self.segs(ch(n)[0], out),
            _ => out.push(Seg {
                dot: None,
                annos: Vec::new(),
                id: n,
                targs: None,
            }),
        }
    }

    fn qualified_name(&self, n: Node) -> J {
        let mut segs = Vec::new();
        self.segs(n, &mut segs);
        let mut c = Vec::new();
        for s in segs {
            if let Some(d) = s.dot {
                c.push(self.t(d));
            }
            c.push(self.ident(s.id));
        }
        r("qualifiedName", c)
    }

    // --- types -----------------------------------------------------------------------------

    fn class_type(&self, n: Node) -> J {
        let mut segs = Vec::new();
        self.segs(n, &mut segs);
        let k = segs.len() - 1;
        let g = segs.iter().position(|s| s.targs.is_some()).unwrap_or(k);
        let a = segs
            .iter()
            .skip(1)
            .position(|s| !s.annos.is_empty())
            .map_or(k, |i| i + 1);
        let m = g.min(a).min(k);
        let mut c = Vec::new();
        if m > 0 {
            let mut pkg = Vec::new();
            for s in &segs[..m] {
                if let Some(d) = s.dot {
                    pkg.push(self.t(d));
                }
                pkg.push(self.ident(s.id));
            }
            c.push(r("packageName", pkg));
        }
        for (i, s) in segs.iter().enumerate().skip(m) {
            if i > 0
                && let Some(d) = s.dot
            {
                c.push(self.t(d));
            }
            for &an in &s.annos {
                c.push(self.annotation(an));
            }
            c.push(r("typeIdentifier", vec![self.t(s.id)]));
            if let Some(ta) = s.targs {
                c.push(self.type_arguments(ta));
            }
        }
        r("classType", c)
    }

    fn type_type(&self, n: Node) -> J {
        let mut c = Vec::new();
        self.type_into(n, &mut c);
        r("typeType", c)
    }

    fn type_into(&self, n: Node, c: &mut Vec<J>) {
        match n.kind() {
            "annotated_type" => {
                for k in ch(n) {
                    if is_annotation(k) {
                        c.push(self.annotation(k));
                    } else {
                        self.type_into(k, c);
                    }
                }
            }
            "array_type" => {
                self.type_into(n.child_by_field_name("element").unwrap(), c);
                self.dims(n.child_by_field_name("dimensions").unwrap(), c);
            }
            "integral_type" | "floating_point_type" | "boolean_type" => {
                c.push(r("primitiveType", vec![self.t(n)]))
            }
            "void_type" => c.push(self.t(n)),
            _ => c.push(r("classOrInterfaceType", vec![self.class_type(n)])),
        }
    }

    fn dims(&self, n: Node, c: &mut Vec<J>) {
        for k in ch(n) {
            c.push(if is_annotation(k) {
                self.annotation(k)
            } else {
                self.t(k)
            });
        }
    }

    fn type_or_void(&self, n: Node) -> J {
        if n.kind() == "void_type" {
            r("typeTypeOrVoid", vec![self.t(n)])
        } else {
            r("typeTypeOrVoid", vec![self.type_type(n)])
        }
    }

    fn type_arguments(&self, n: Node) -> J {
        let c = ch(n)
            .into_iter()
            .map(|k| match k.kind() {
                "<" | ">" | "," => self.t(k),
                "wildcard" => r("typeArgument", self.wildcard(k)),
                _ => r("typeArgument", vec![self.type_type(k)]),
            })
            .collect();
        r("typeArguments", c)
    }

    fn wildcard(&self, n: Node) -> Vec<J> {
        ch(n)
            .into_iter()
            .map(|k| match k.kind() {
                "?" | "extends" | "super" => self.t(k),
                _ if is_annotation(k) => self.annotation(k),
                _ => self.type_type(k),
            })
            .collect()
    }

    fn type_list(&self, n: Node) -> J {
        r(
            "typeList",
            ch(n)
                .into_iter()
                .map(|k| {
                    if k.kind() == "," {
                        self.t(k)
                    } else {
                        self.type_type(k)
                    }
                })
                .collect(),
        )
    }

    fn non_wildcard(&self, ta: Node) -> J {
        let k = ch(ta);
        let inner: Vec<J> = k[1..k.len() - 1]
            .iter()
            .map(|&x| {
                if x.kind() == "," {
                    self.t(x)
                } else {
                    self.type_type(x)
                }
            })
            .collect();
        r(
            "nonWildcardTypeArguments",
            vec![self.t(k[0]), r("typeList", inner), self.t(k[k.len() - 1])],
        )
    }

    fn type_parameters(&self, n: Node) -> J {
        let c = ch(n)
            .into_iter()
            .map(|k| {
                if k.kind() == "type_parameter" {
                    self.type_parameter(k)
                } else {
                    self.t(k)
                }
            })
            .collect();
        r("typeParameters", c)
    }

    fn type_parameter(&self, n: Node) -> J {
        let mut c = Vec::new();
        for k in ch(n) {
            if is_annotation(k) {
                c.push(self.annotation(k));
            } else if k.kind() == "type_bound" {
                let mut bound = Vec::new();
                for b in ch(k) {
                    match b.kind() {
                        "extends" => c.push(self.t(b)),
                        "&" => bound.push(self.t(b)),
                        "annotated_type" if bound.is_empty() => {
                            let parts = ch(b);
                            for &p in &parts[..parts.len() - 1] {
                                c.push(self.annotation(p));
                            }
                            bound.push(self.type_type(parts[parts.len() - 1]));
                        }
                        _ => bound.push(self.type_type(b)),
                    }
                }
                c.push(r("typeBound", bound));
            } else {
                c.push(self.ident(k));
            }
        }
        r("typeParameter", c)
    }

    // --- annotations and modifiers ---------------------------------------------------------

    fn annotation(&self, n: Node) -> J {
        let k = ch(n);
        let mut c = vec![self.t(k[0]), self.qualified_name(k[1])];
        if let Some(&args) = k.get(2) {
            let inner = ch(args)
                .into_iter()
                .map(|a| match a.kind() {
                    "(" | ")" | "," => self.t(a),
                    "element_value_pair" => {
                        let p = ch(a);
                        r(
                            "annotationFieldValue",
                            vec![self.ident(p[0]), self.t(p[1]), self.annotation_value(p[2])],
                        )
                    }
                    _ => r("annotationFieldValue", vec![self.annotation_value(a)]),
                })
                .collect();
            c.push(r("annotationFieldValues", inner));
        }
        r("annotation", c)
    }

    fn annotation_value(&self, n: Node) -> J {
        match n.kind() {
            "element_value_array_initializer" => r(
                "annotationValue",
                ch(n)
                    .into_iter()
                    .map(|k| {
                        if matches!(k.kind(), "{" | "}" | ",") {
                            self.t(k)
                        } else {
                            self.annotation_value(k)
                        }
                    })
                    .collect(),
            ),
            _ if is_annotation(n) => r("annotationValue", vec![self.annotation(n)]),
            _ => r("annotationValue", vec![self.ex(n)]),
        }
    }

    fn element_value(&self, n: Node) -> J {
        match n.kind() {
            "element_value_array_initializer" => r(
                "elementValue",
                vec![r(
                    "elementValueArrayInitializer",
                    ch(n)
                        .into_iter()
                        .map(|k| {
                            if matches!(k.kind(), "{" | "}" | ",") {
                                self.t(k)
                            } else {
                                self.element_value(k)
                            }
                        })
                        .collect(),
                )],
            ),
            _ if is_annotation(n) => r("elementValue", vec![self.annotation(n)]),
            _ => r("elementValue", vec![self.ex(n)]),
        }
    }

    fn mods<'t>(&self, n: Node<'t>) -> Vec<Node<'t>> {
        ch(n)
            .into_iter()
            .find(|k| k.kind() == "modifiers")
            .map(ch)
            .unwrap_or_default()
    }

    fn coim(&self, m: Node) -> J {
        r(
            "classOrInterfaceModifier",
            vec![if is_annotation(m) {
                self.annotation(m)
            } else {
                self.t(m)
            }],
        )
    }

    fn modifier(&self, m: Node) -> J {
        if MODIFIER_ONLY.contains(&self.src.text(m)) {
            r("modifier", vec![self.t(m)])
        } else {
            r("modifier", vec![self.coim(m)])
        }
    }

    fn varmod(&self, m: Node) -> J {
        r(
            "variableModifier",
            vec![if is_annotation(m) {
                self.annotation(m)
            } else {
                self.t(m)
            }],
        )
    }

    fn annos(&self, n: Node) -> Vec<J> {
        self.mods(n)
            .into_iter()
            .map(|m| {
                if is_annotation(m) {
                    self.annotation(m)
                } else {
                    self.t(m)
                }
            })
            .collect()
    }

    // --- compilation unit ------------------------------------------------------------------

    fn program(&self, root: Node) -> J {
        let k = ch(root);
        let eof = J::T(self.eof());
        if k.iter().any(|n| n.kind() == "module_declaration") {
            let mut c: Vec<J> = Vec::new();
            for n in &k {
                c.push(if n.kind() == "import_declaration" {
                    self.import(*n)
                } else {
                    self.module(*n)
                });
            }
            return r("compilationunit", vec![r("modularCompulationUnit", c), eof]);
        }
        let compact = k.iter().any(|n| {
            !(is_decl(*n) || matches!(n.kind(), "package_declaration" | "import_declaration" | ";"))
        });
        let mut c = Vec::new();
        for n in k {
            c.push(match n.kind() {
                "package_declaration" => {
                    let mut p = Vec::new();
                    for x in ch(n) {
                        p.push(match x.kind() {
                            "package" | ";" => self.t(x),
                            _ if is_annotation(x) => self.annotation(x),
                            _ => self.qualified_name(x),
                        });
                    }
                    r("packageDeclaration", p)
                }
                "import_declaration" => self.import(n),
                ";" => self.t(n),
                _ if is_decl(n) => self.type_declaration(n),
                "local_variable_declaration" => {
                    let k = ch(n);
                    let mut c: Vec<J> =
                        self.mods(n).into_iter().map(|m| self.modifier(m)).collect();
                    let ty = n.child_by_field_name("type").unwrap();
                    let field = r(
                        "fieldDeclaration",
                        vec![
                            self.type_type(ty),
                            self.declarators(&k),
                            self.t(k[k.len() - 1]),
                        ],
                    );
                    c.push(r("memberDeclaration", vec![field]));
                    r("classBodyDeclaration", c)
                }
                _ => self.class_body_decl(n),
            });
        }
        c.push(eof);
        r(
            if compact {
                "compactCompilationUnit"
            } else {
                "compilationunit"
            },
            c,
        )
    }

    fn import(&self, n: Node) -> J {
        let k = ch(n);
        if let Some(&name) = k.iter().find(|x| x.kind() == "scoped_identifier") {
            let mut segs = Vec::new();
            self.segs(name, &mut segs);
            if segs.len() > 1 && segs[1].dot.is_none() && self.src.text(segs[0].id) == "module" {
                let mut c = vec![
                    self.t(k[0]),
                    self.tk("'module'", segs[0].id.start_byte(), segs[0].id.end_byte()),
                ];
                let mut q = Vec::new();
                for s in &segs[1..] {
                    if let Some(d) = s.dot {
                        q.push(self.t(d));
                    }
                    q.push(self.ident(s.id));
                }
                c.push(r("qualifiedName", q));
                c.extend(k[2..].iter().map(|&x| self.t(x)));
                return r("importDeclaration", c);
            }
        }
        let c = k
            .into_iter()
            .map(|x| match x.kind() {
                "identifier" | "scoped_identifier" => self.qualified_name(x),
                _ => self.t(x),
            })
            .collect();
        r("importDeclaration", c)
    }

    fn module(&self, n: Node) -> J {
        let mut c = Vec::new();
        for x in ch(n) {
            match x.kind() {
                "module_body" => {
                    for d in ch(x) {
                        if d.kind() == "module_directive" {
                            let inner = ch(d)[0];
                            let dc = ch(inner)
                                .into_iter()
                                .map(|y| match y.kind() {
                                    "identifier" | "scoped_identifier" => self.qualified_name(y),
                                    "requires_modifier" => r("requiresModifier", vec![self.t(y)]),
                                    _ => self.t(y),
                                })
                                .collect();
                            c.push(r("moduleDirective", dc));
                        } else {
                            c.push(self.t(d));
                        }
                    }
                }
                "identifier" | "scoped_identifier" => c.push(self.qualified_name(x)),
                _ if is_annotation(x) => c.push(self.annotation(x)),
                _ => c.push(self.t(x)),
            }
        }
        r("moduleDeclaration", c)
    }

    fn type_declaration(&self, n: Node) -> J {
        let mut c: Vec<J> = self.mods(n).into_iter().map(|m| self.coim(m)).collect();
        c.push(self.decl(n));
        r("typeDeclaration", c)
    }

    /// The declaration rule of a type declaration, without its modifiers.
    fn decl(&self, n: Node) -> J {
        match n.kind() {
            "class_declaration" => self.class_decl(n),
            "interface_declaration" => self.interface_decl(n),
            "enum_declaration" => self.enum_decl(n),
            "record_declaration" => self.record_decl(n),
            _ => self.annotation_type_decl(n),
        }
    }

    // --- type declarations -----------------------------------------------------------------

    fn class_decl(&self, n: Node) -> J {
        let mut c = Vec::new();
        for k in ch(n) {
            match k.kind() {
                "modifiers" => {}
                "class" => c.push(self.t(k)),
                "identifier" => c.push(self.ident(k)),
                "type_parameters" => c.push(self.type_parameters(k)),
                "superclass" => {
                    let s = ch(k);
                    c.push(self.t(s[0]));
                    c.push(self.type_type(s[1]));
                }
                "super_interfaces" | "permits" | "extends_interfaces" => {
                    let s = ch(k);
                    c.push(self.t(s[0]));
                    c.push(self.type_list(s[1]));
                }
                _ => c.push(self.class_body(k)),
            }
        }
        r("classDeclaration", c)
    }

    fn class_body(&self, n: Node) -> J {
        let c = ch(n)
            .into_iter()
            .map(|k| {
                if matches!(k.kind(), "{" | "}") {
                    self.t(k)
                } else {
                    self.class_body_decl(k)
                }
            })
            .collect();
        r("classBody", c)
    }

    fn class_body_decl(&self, m: Node) -> J {
        match m.kind() {
            ";" => r("classBodyDeclaration", vec![self.t(m)]),
            "block" => r("classBodyDeclaration", vec![self.block(m)]),
            "static_initializer" => {
                let k = ch(m);
                r("classBodyDeclaration", vec![self.t(k[0]), self.block(k[1])])
            }
            _ => {
                let mut c: Vec<J> = self.mods(m).into_iter().map(|x| self.modifier(x)).collect();
                c.push(r("memberDeclaration", vec![self.member(m)]));
                r("classBodyDeclaration", c)
            }
        }
    }

    fn member(&self, m: Node) -> J {
        match m.kind() {
            "field_declaration" => {
                let k = ch(m);
                let ty = m.child_by_field_name("type").unwrap();
                r(
                    "fieldDeclaration",
                    vec![
                        self.type_type(ty),
                        self.declarators(&k),
                        self.t(k[k.len() - 1]),
                    ],
                )
            }
            "method_declaration" => self.method(m),
            "constructor_declaration" => self.constructor(m),
            _ => self.decl(m),
        }
    }

    fn method(&self, m: Node) -> J {
        let (tparams, rest) = self.method_header(m, false);
        let inner = r("methodDeclaration", rest);
        match tparams {
            Some(tp) => r("genericMethodDeclaration", vec![tp, inner]),
            None => inner,
        }
    }

    /// The type parameters and the rest of a method header and body. Annotations after the type
    /// parameters go into the type, or before it when `own_annotations` (interface methods).
    fn method_header(&self, m: Node, own_annotations: bool) -> (Option<J>, Vec<J>) {
        let mut tparams = None;
        let mut c = Vec::new();
        let mut pending = Vec::new();
        let ty = m.child_by_field_name("type").unwrap();
        for k in ch(m) {
            match k.kind() {
                "modifiers" => {}
                "type_parameters" => tparams = Some(self.type_parameters(k)),
                _ if is_annotation(k) => pending.push(k),
                _ if k.id() == ty.id() => {
                    if own_annotations || pending.is_empty() {
                        c.extend(pending.drain(..).map(|a| self.annotation(a)));
                        c.push(self.type_or_void(k));
                    } else {
                        let mut t: Vec<J> = pending.drain(..).map(|a| self.annotation(a)).collect();
                        self.type_into(k, &mut t);
                        c.push(r("typeTypeOrVoid", vec![r("typeType", t)]));
                    }
                }
                "identifier" => c.push(self.ident(k)),
                "formal_parameters" => c.push(self.formal_parameters(k)),
                "dimensions" => self.dims(k, &mut c),
                "throws" => self.throws(k, &mut c),
                "block" => c.push(r("methodBody", vec![self.block(k)])),
                ";" => c.push(r("methodBody", vec![self.t(k)])),
                _ => c.push(self.t(k)),
            }
        }
        (tparams, c)
    }

    fn throws(&self, n: Node, c: &mut Vec<J>) {
        let k = ch(n);
        c.push(self.t(k[0]));
        let list = k[1..]
            .iter()
            .map(|&x| {
                if x.kind() == "," {
                    self.t(x)
                } else {
                    self.qualified_name(x)
                }
            })
            .collect();
        c.push(r("qualifiedNameList", list));
    }

    fn constructor(&self, m: Node) -> J {
        let mut tparams = None;
        let mut c = Vec::new();
        for k in ch(m) {
            match k.kind() {
                "modifiers" => {}
                "type_parameters" => tparams = Some(self.type_parameters(k)),
                "identifier" => c.push(self.ident(k)),
                "formal_parameters" => c.push(self.formal_parameters(k)),
                "throws" => self.throws(k, &mut c),
                _ => c.push(self.block(k)),
            }
        }
        let inner = r("constructorDeclaration", c);
        match tparams {
            Some(tp) => r("genericConstructorDeclaration", vec![tp, inner]),
            None => inner,
        }
    }

    fn interface_decl(&self, n: Node) -> J {
        let mut c = Vec::new();
        for k in ch(n) {
            match k.kind() {
                "modifiers" => {}
                "interface" => c.push(self.t(k)),
                "identifier" => c.push(self.ident(k)),
                "type_parameters" => c.push(self.type_parameters(k)),
                "extends_interfaces" | "permits" => {
                    let s = ch(k);
                    c.push(self.t(s[0]));
                    c.push(self.type_list(s[1]));
                }
                _ => {
                    let body = ch(k)
                        .into_iter()
                        .map(|x| match x.kind() {
                            "{" | "}" => self.t(x),
                            ";" => r("interfaceBodyDeclaration", vec![self.t(x)]),
                            _ => self.interface_member(x),
                        })
                        .collect();
                    c.push(r("interfaceBody", body));
                }
            }
        }
        r("interfaceDeclaration", c)
    }

    fn interface_member(&self, x: Node) -> J {
        let mods = self.mods(x);
        let mut c = Vec::new();
        let inner = match x.kind() {
            "method_declaration" => {
                let split = mods
                    .iter()
                    .position(|&m| {
                        !(is_annotation(m) || CLASS_MODIFIERS.contains(&self.src.text(m)))
                    })
                    .unwrap_or(mods.len());
                c.extend(mods[..split].iter().map(|&m| self.modifier(m)));
                let mut own: Vec<J> = mods[split..]
                    .iter()
                    .map(|&m| {
                        r(
                            "interfaceMethodModifier",
                            vec![if is_annotation(m) {
                                self.annotation(m)
                            } else {
                                self.t(m)
                            }],
                        )
                    })
                    .collect();
                let (tparams, rest) = self.method_header(x, true);
                let common = r("interfaceCommonBodyDeclaration", rest);
                match tparams {
                    Some(tp) => {
                        own.push(tp);
                        own.push(common);
                        r("genericInterfaceMethodDeclaration", own)
                    }
                    None => {
                        own.push(common);
                        r("interfaceMethodDeclaration", own)
                    }
                }
            }
            "constant_declaration" => {
                c.extend(mods.iter().map(|&m| self.modifier(m)));
                let mut d = Vec::new();
                for k in ch(x) {
                    match k.kind() {
                        "modifiers" => {}
                        "variable_declarator" => {
                            let mut cd = Vec::new();
                            for v in ch(k) {
                                match v.kind() {
                                    "dimensions" => self.dims(v, &mut cd),
                                    "=" => cd.push(self.t(v)),
                                    "identifier" | "underscore_pattern" if cd.is_empty() => {
                                        cd.push(self.ident(v))
                                    }
                                    _ => cd.push(self.var_init(v)),
                                }
                            }
                            d.push(r("constantDeclarator", cd));
                        }
                        "," | ";" => d.push(self.t(k)),
                        _ => d.push(self.type_type(k)),
                    }
                }
                r("constDeclaration", d)
            }
            _ => {
                c.extend(mods.iter().map(|&m| self.modifier(m)));
                self.decl(x)
            }
        };
        c.push(r("interfaceMemberDeclaration", vec![inner]));
        r("interfaceBodyDeclaration", c)
    }

    fn enum_decl(&self, n: Node) -> J {
        let mut c = Vec::new();
        for k in ch(n) {
            match k.kind() {
                "modifiers" => {}
                "enum" => c.push(self.t(k)),
                "identifier" => c.push(self.ident(k)),
                "super_interfaces" => {
                    let s = ch(k);
                    c.push(self.t(s[0]));
                    c.push(self.type_list(s[1]));
                }
                _ => {
                    let body = ch(k);
                    let last_const = body.iter().rposition(|b| b.kind() == "enum_constant");
                    let mut consts = Vec::new();
                    for (i, &b) in body.iter().enumerate() {
                        match b.kind() {
                            "enum_constant" => consts.push(self.enum_constant(b)),
                            "," if last_const.is_some_and(|l| i < l) => consts.push(self.t(b)),
                            "enum_body_declarations" | "," | "}" => {
                                if !consts.is_empty() {
                                    c.push(r("enumConstants", std::mem::take(&mut consts)));
                                }
                                if b.kind() == "enum_body_declarations" {
                                    let d = ch(b)
                                        .into_iter()
                                        .map(|x| {
                                            if x.kind() == ";"
                                                && x.parent() == Some(b)
                                                && x.start_byte() == b.start_byte()
                                            {
                                                self.t(x)
                                            } else {
                                                self.class_body_decl(x)
                                            }
                                        })
                                        .collect();
                                    c.push(r("enumBodyDeclarations", d));
                                } else {
                                    c.push(self.t(b));
                                }
                            }
                            _ => c.push(self.t(b)),
                        }
                    }
                }
            }
        }
        r("enumDeclaration", c)
    }

    fn enum_constant(&self, n: Node) -> J {
        let mut c = self.annos(n);
        for k in ch(n) {
            match k.kind() {
                "modifiers" => {}
                "identifier" => c.push(self.ident(k)),
                "argument_list" => c.push(self.arguments(k)),
                _ => c.push(self.class_body(k)),
            }
        }
        r("enumConstant", c)
    }

    fn record_decl(&self, n: Node) -> J {
        let mut c = Vec::new();
        for k in ch(n) {
            match k.kind() {
                "modifiers" => {}
                "record" => c.push(self.t(k)),
                "identifier" => c.push(self.ident(k)),
                "type_parameters" => c.push(self.type_parameters(k)),
                "formal_parameters" => c.push(self.record_header(k)),
                "super_interfaces" => {
                    let s = ch(k);
                    c.push(self.t(s[0]));
                    c.push(self.type_list(s[1]));
                }
                _ => {
                    let body = ch(k)
                        .into_iter()
                        .map(|x| match x.kind() {
                            "{" | "}" => self.t(x),
                            "compact_constructor_declaration" => {
                                let mut cc: Vec<J> =
                                    self.mods(x).into_iter().map(|m| self.modifier(m)).collect();
                                for y in ch(x) {
                                    match y.kind() {
                                        "modifiers" => {}
                                        "identifier" => cc.push(self.ident(y)),
                                        _ => cc.push(self.block(y)),
                                    }
                                }
                                r("compactConstructorDeclaration", cc)
                            }
                            _ => self.class_body_decl(x),
                        })
                        .collect();
                    c.push(r("recordBody", body));
                }
            }
        }
        r("recordDeclaration", c)
    }

    fn record_header(&self, n: Node) -> J {
        let k = ch(n);
        let mut c = vec![self.t(k[0])];
        if k.len() > 2 {
            let comps = k[1..k.len() - 1]
                .iter()
                .map(|&p| {
                    if p.kind() == "," {
                        return self.t(p);
                    }
                    let mut rc = self.annos(p);
                    for y in ch(p) {
                        match y.kind() {
                            "modifiers" => {}
                            "..." => rc.push(self.t(y)),
                            "identifier" | "underscore_pattern" => rc.push(self.ident(y)),
                            "variable_declarator" => rc.push(self.ident(ch(y)[0])),
                            _ if is_annotation(y) => rc.push(self.annotation(y)),
                            _ => rc.push(self.type_type(y)),
                        }
                    }
                    r("recordComponent", rc)
                })
                .collect();
            c.push(r("recordComponentList", comps));
        }
        c.push(self.t(k[k.len() - 1]));
        r("recordHeader", c)
    }

    fn annotation_type_decl(&self, n: Node) -> J {
        let mut c = Vec::new();
        for k in ch(n) {
            match k.kind() {
                "modifiers" => {}
                "@interface" => c.extend(self.op(k)),
                "identifier" => c.push(self.ident(k)),
                _ => {
                    let body = ch(k)
                        .into_iter()
                        .map(|x| match x.kind() {
                            "{" | "}" => self.t(x),
                            ";" => r("annotationTypeElementDeclaration", vec![self.t(x)]),
                            _ => self.annotation_element(x),
                        })
                        .collect();
                    c.push(r("annotationTypeBody", body));
                }
            }
        }
        r("annotationTypeDeclaration", c)
    }

    fn annotation_element(&self, x: Node) -> J {
        let mut c: Vec<J> = self.mods(x).into_iter().map(|m| self.modifier(m)).collect();
        let k = ch(x);
        let rest = match x.kind() {
            "annotation_type_element_declaration" => {
                let mut ty = None;
                let mut m = Vec::new();
                let mut semi = None;
                let mut i = 0;
                while i < k.len() {
                    let y = k[i];
                    match y.kind() {
                        "modifiers" => {}
                        "(" | ")" => m.push(self.t(y)),
                        ";" => semi = Some(self.t(y)),
                        "dimensions" => self.dims(y, &mut m),
                        "default" => {
                            m.push(r(
                                "defaultValue",
                                vec![self.t(y), self.element_value(k[i + 1])],
                            ));
                            i += 1;
                        }
                        _ if ty.is_none() => ty = Some(self.type_type(y)),
                        _ => m.push(self.ident(y)),
                    }
                    i += 1;
                }
                let mut rest = vec![ty.unwrap()];
                rest.push(r(
                    "annotationMethodOrConstantRest",
                    vec![r("annotationMethodRest", m)],
                ));
                rest.extend(semi);
                rest
            }
            "constant_declaration" => {
                let ty = x.child_by_field_name("type").unwrap();
                vec![
                    self.type_type(ty),
                    r(
                        "annotationMethodOrConstantRest",
                        vec![r("annotationConstantRest", vec![self.declarators(&k)])],
                    ),
                    self.t(k[k.len() - 1]),
                ]
            }
            _ => vec![self.decl(x)],
        };
        c.push(r("annotationTypeElementRest", rest));
        r("annotationTypeElementDeclaration", c)
    }

    // --- parameters and variables ----------------------------------------------------------

    fn formal_parameters(&self, n: Node) -> J {
        let k = ch(n);
        let mut c = vec![self.t(k[0])];
        let items = &k[1..k.len() - 1];
        if let Some((&head, tail)) = items.split_first() {
            c.push(self.formal_parameter(head));
            if let Some((&comma, rest)) = tail.split_first() {
                c.push(self.t(comma));
                c.push(self.formal_parameter_list(rest));
            }
        }
        c.push(self.t(k[k.len() - 1]));
        r("formalParameters", c)
    }

    fn formal_parameter_list(&self, items: &[Node]) -> J {
        r(
            "formalParameterList",
            items
                .iter()
                .map(|&p| {
                    if p.kind() == "," {
                        self.t(p)
                    } else {
                        self.formal_parameter(p)
                    }
                })
                .collect(),
        )
    }

    fn formal_parameter(&self, p: Node) -> J {
        if p.kind() == "receiver_parameter" {
            let mut c = Vec::new();
            let k = ch(p);
            let mut annos = Vec::new();
            let mut seen_type = false;
            for y in k {
                match y.kind() {
                    _ if is_annotation(y) && !seen_type => annos.push(self.annotation(y)),
                    "identifier" if seen_type => c.push(self.ident(y)),
                    "." | "this" => c.push(self.t(y)),
                    _ => {
                        seen_type = true;
                        let mut t = std::mem::take(&mut annos);
                        self.type_into(y, &mut t);
                        c.push(r("typeType", t));
                    }
                }
            }
            return r("receiverParameter", c);
        }
        let mut c: Vec<J> = self.mods(p).into_iter().map(|m| self.varmod(m)).collect();
        let mut id = Vec::new();
        for y in ch(p) {
            match y.kind() {
                "modifiers" => {}
                "..." => c.push(self.t(y)),
                _ if is_annotation(y) => c.push(self.annotation(y)),
                "identifier" | "underscore_pattern"
                    if !c.is_empty()
                        || p.kind() == "formal_parameter"
                            && id.is_empty()
                            && self.has_type_before(p, y) =>
                {
                    id.push(self.ident(y))
                }
                "dimensions" => self.dims(y, &mut id),
                "variable_declarator" => {
                    for v in ch(y) {
                        if v.kind() == "dimensions" {
                            self.dims(v, &mut id);
                        } else {
                            id.push(self.ident(v));
                        }
                    }
                }
                _ => c.push(self.type_type(y)),
            }
        }
        c.push(r("variableDeclaratorId", id));
        r("formalParameter", c)
    }

    fn has_type_before(&self, p: Node, y: Node) -> bool {
        p.child_by_field_name("type")
            .is_some_and(|t| t.end_byte() <= y.start_byte())
    }

    fn declarators(&self, k: &[Node]) -> J {
        let mut c = Vec::new();
        let mut started = false;
        for &x in k {
            match x.kind() {
                "variable_declarator" => {
                    started = true;
                    c.push(self.declarator(x));
                }
                "," if started => c.push(self.t(x)),
                _ => {}
            }
        }
        r("variableDeclarators", c)
    }

    fn declarator(&self, d: Node) -> J {
        let mut id = Vec::new();
        let mut c = Vec::new();
        for v in ch(d) {
            match v.kind() {
                "dimensions" => self.dims(v, &mut id),
                "=" => c.push(self.t(v)),
                _ if c.is_empty() => id.push(self.ident(v)),
                _ => c.push(self.var_init(v)),
            }
        }
        c.insert(0, r("variableDeclaratorId", id));
        r("variableDeclarator", c)
    }

    fn var_init(&self, v: Node) -> J {
        if v.kind() == "array_initializer" {
            r("variableInitializer", vec![self.array_initializer(v)])
        } else {
            r("variableInitializer", vec![self.ex(v)])
        }
    }

    fn array_initializer(&self, n: Node) -> J {
        r(
            "arrayInitializer",
            ch(n)
                .into_iter()
                .map(|k| {
                    if matches!(k.kind(), "{" | "}" | ",") {
                        self.t(k)
                    } else {
                        self.var_init(k)
                    }
                })
                .collect(),
        )
    }

    /// `localVariableDeclaration` and the `;` after it.
    fn local_var(&self, n: Node) -> (J, J) {
        let k = ch(n);
        let mut c: Vec<J> = self.mods(n).into_iter().map(|m| self.varmod(m)).collect();
        let ty = n.child_by_field_name("type").unwrap();
        let decls: Vec<Node> = k
            .iter()
            .copied()
            .filter(|x| x.kind() == "variable_declarator")
            .collect();
        if self.src.text(ty) == "var" && decls.len() == 1 {
            c.push(self.t(ty));
            for v in ch(decls[0]) {
                match v.kind() {
                    "=" => c.push(self.t(v)),
                    "identifier" | "underscore_pattern" if c.len() == 1 + self.mods(n).len() => {
                        c.push(self.ident(v))
                    }
                    _ => c.push(self.ex(v)),
                }
            }
        } else {
            c.push(self.type_type(ty));
            c.push(self.declarators(&k));
        }
        (r("localVariableDeclaration", c), self.t(k[k.len() - 1]))
    }

    // --- statements ------------------------------------------------------------------------

    fn block(&self, n: Node) -> J {
        let k = ch(n);
        let mut c = vec![self.t(k[0])];
        c.extend(self.block_statements(&k[1..k.len() - 1]));
        c.push(self.t(k[k.len() - 1]));
        r("block", c)
    }

    fn block_statements(&self, k: &[Node]) -> Vec<J> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < k.len() {
            let s = k[i];
            // tree-sitter-java 0.23.5 reads `super(x);` after other statements (JEP 513) as an ERROR
            // holding `super` and a parenthesized expression statement.
            if s.kind() == "ERROR"
                && k.get(i + 1)
                    .is_some_and(|n| n.kind() == "expression_statement")
            {
                let ctor = ch(s);
                let next = ch(k[i + 1]);
                if ctor.len() == 1
                    && matches!(ctor[0].kind(), "super" | "this")
                    && next[0].kind() == "parenthesized_expression"
                {
                    let p = ch(next[0]);
                    let args = r(
                        "arguments",
                        vec![
                            self.t(p[0]),
                            r("expressionList", vec![self.ex(p[1])]),
                            self.t(p[2]),
                        ],
                    );
                    let call = r(
                        "expression",
                        vec![r("methodCall", vec![self.t(ctor[0]), args])],
                    );
                    out.push(r(
                        "blockStatement",
                        vec![r("statement", vec![call, self.t(next[1])])],
                    ));
                    i += 2;
                    continue;
                }
            }
            // `switchExpression ';'?` takes the empty statement after it.
            if s.kind() == "switch_expression" && self.switch_as_expression(s) {
                let mut c = vec![r("switchExpression", self.switch_expression(s))];
                if k.get(i + 1).is_some_and(|n| n.kind() == ";") {
                    c.push(self.t(k[i + 1]));
                    i += 1;
                }
                out.push(r("blockStatement", vec![r("statement", c)]));
            } else {
                out.push(self.block_statement(s));
            }
            i += 1;
        }
        out
    }

    fn block_statement(&self, s: Node) -> J {
        match s.kind() {
            "local_variable_declaration" => {
                let (d, semi) = self.local_var(s);
                r("blockStatement", vec![d, semi])
            }
            _ if is_decl(s) => {
                let mut c: Vec<J> = self.mods(s).into_iter().map(|m| self.coim(m)).collect();
                c.push(self.decl(s));
                r("blockStatement", vec![r("localTypeDeclaration", c)])
            }
            "explicit_constructor_invocation" => {
                r("blockStatement", vec![self.constructor_call(s)])
            }
            _ => r("blockStatement", vec![self.statement(s)]),
        }
    }

    fn constructor_call(&self, s: Node) -> J {
        let k = ch(s);
        let args = s.child_by_field_name("arguments").unwrap();
        let semi = self.t(k[k.len() - 1]);
        let e = match s.child_by_field_name("object") {
            Some(obj) => {
                let ctor = s.child_by_field_name("constructor").unwrap();
                let dot = k.iter().find(|x| x.kind() == ".").copied().unwrap();
                // `methodCall` comes before `SUPER superSuffix` among the member alternatives.
                r(
                    "expression",
                    vec![
                        self.ex(obj),
                        self.t(dot),
                        r("methodCall", vec![self.t(ctor), self.arguments(args)]),
                    ],
                )
            }
            None => {
                let ctor = s.child_by_field_name("constructor").unwrap();
                r(
                    "expression",
                    vec![r("methodCall", vec![self.t(ctor), self.arguments(args)])],
                )
            }
        };
        r("statement", vec![e, semi])
    }

    /// `(` expression `)` of a parenthesized condition, as three children.
    fn paren(&self, p: Node, c: &mut Vec<J>) {
        let k = ch(p);
        c.push(self.t(k[0]));
        c.push(self.ex(k[1]));
        c.push(self.t(k[2]));
    }

    fn statement(&self, s: Node) -> J {
        let k = ch(s);
        let mut c = Vec::new();
        match s.kind() {
            "block" => c.push(self.block(s)),
            "expression_statement" => {
                c.push(self.ex(k[0]));
                c.push(self.t(k[1]));
            }
            "labeled_statement" => {
                c.push(self.ident(k[0]));
                c.push(self.t(k[1]));
                c.push(self.statement(k[2]));
            }
            "if_statement" | "while_statement" | "do_statement" | "synchronized_statement" => {
                for x in k {
                    match x.kind() {
                        "parenthesized_expression" => self.paren(x, &mut c),
                        "if" | "else" | "while" | "do" | "synchronized" | ";" => c.push(self.t(x)),
                        "block" if s.kind() == "synchronized_statement" => c.push(self.block(x)),
                        _ => c.push(self.statement(x)),
                    }
                }
            }
            "for_statement" => self.for_statement(s, &mut c),
            "enhanced_for_statement" => self.enhanced_for(s, &mut c),
            ";" => c.push(self.t(s)),
            "assert_statement" | "break_statement" | "continue_statement" | "return_statement"
            | "yield_statement" | "throw_statement" => {
                for x in k {
                    match x.kind() {
                        "assert" | "break" | "continue" | "return" | "yield" | "throw" | ";"
                        | ":" => c.push(self.t(x)),
                        "identifier"
                            if matches!(s.kind(), "break_statement" | "continue_statement") =>
                        {
                            c.push(self.ident(x))
                        }
                        _ => c.push(self.ex(x)),
                    }
                }
            }
            "switch_expression" => {
                if self.switch_as_expression(s) {
                    c.push(r("switchExpression", self.switch_expression(s)));
                } else {
                    self.switch_statement(s, &mut c);
                }
            }
            "try_statement" | "try_with_resources_statement" => {
                for x in k {
                    match x.kind() {
                        "try" => c.push(self.t(x)),
                        "block" => c.push(self.block(x)),
                        "catch_clause" => c.push(self.catch_clause(x)),
                        "finally_clause" => {
                            let f = ch(x);
                            c.push(r("finallyBlock", vec![self.t(f[0]), self.block(f[1])]));
                        }
                        _ => c.push(self.resource_spec(x)),
                    }
                }
            }
            "local_variable_declaration" => {
                // A declaration where only a statement fits (an if branch): not valid Java.
                let (d, semi) = self.local_var(s);
                c.push(d);
                c.push(semi);
            }
            _ => c.push(self.raw(s)),
        }
        r("statement", c)
    }

    fn for_statement(&self, s: Node, c: &mut Vec<J>) {
        let k = ch(s);
        c.push(self.t(k[0]));
        c.push(self.t(k[1]));
        let mut fc = Vec::new();
        let mut i = 2;
        if k[i].kind() == "local_variable_declaration" {
            let (d, semi) = self.local_var(k[i]);
            fc.push(r("forInit", vec![d]));
            fc.push(semi);
            i += 1;
        } else {
            let mut list = Vec::new();
            while k[i].kind() != ";" {
                list.push(if k[i].kind() == "," {
                    self.t(k[i])
                } else {
                    self.ex(k[i])
                });
                i += 1;
            }
            if !list.is_empty() {
                fc.push(r("forInit", vec![r("expressionList", list)]));
            }
            fc.push(self.t(k[i]));
            i += 1;
        }
        if k[i].kind() != ";" {
            fc.push(self.ex(k[i]));
            i += 1;
        }
        fc.push(self.t(k[i]));
        i += 1;
        let mut list = Vec::new();
        while k[i].kind() != ")" {
            list.push(if k[i].kind() == "," {
                self.t(k[i])
            } else {
                self.ex(k[i])
            });
            i += 1;
        }
        if !list.is_empty() {
            fc.push(r("expressionList", list));
        }
        c.push(r("forControl", fc));
        c.push(self.t(k[i]));
        c.push(self.statement(k[i + 1]));
    }

    fn enhanced_for(&self, s: Node, c: &mut Vec<J>) {
        let k = ch(s);
        let ty = s.child_by_field_name("type").unwrap();
        let value = s.child_by_field_name("value").unwrap();
        let body = s.child_by_field_name("body").unwrap();
        c.push(self.t(k[0]));
        c.push(self.t(k[1]));
        let mut e: Vec<J> = self.mods(s).into_iter().map(|m| self.varmod(m)).collect();
        e.push(if self.src.text(ty) == "var" {
            self.t(ty)
        } else {
            self.type_type(ty)
        });
        let mut id = Vec::new();
        for x in &k {
            if x.start_byte() >= ty.end_byte() && x.end_byte() <= value.start_byte() {
                match x.kind() {
                    "dimensions" => self.dims(*x, &mut id),
                    ":" => {}
                    _ => id.push(self.ident(*x)),
                }
            }
        }
        e.push(r("variableDeclaratorId", id));
        let colon = k.iter().find(|x| x.kind() == ":").copied().unwrap();
        e.push(self.t(colon));
        e.push(self.ex(value));
        c.push(r("forControl", vec![r("enhancedForControl", e)]));
        let close = k.iter().rev().find(|x| x.kind() == ")").copied().unwrap();
        c.push(self.t(close));
        c.push(self.statement(body));
    }

    fn catch_clause(&self, x: Node) -> J {
        let mut c = Vec::new();
        for y in ch(x) {
            match y.kind() {
                "catch_formal_parameter" => {
                    c.extend(self.mods(y).into_iter().map(|m| self.varmod(m)));
                    for z in ch(y) {
                        match z.kind() {
                            "modifiers" => {}
                            "catch_type" => {
                                let types = ch(z)
                                    .into_iter()
                                    .map(|t| {
                                        if t.kind() == "|" {
                                            self.t(t)
                                        } else {
                                            self.qualified_name(t)
                                        }
                                    })
                                    .collect();
                                c.push(r("catchType", types));
                            }
                            "dimensions" => self.dims(z, &mut c),
                            _ => c.push(self.ident(z)),
                        }
                    }
                }
                "block" => c.push(self.block(y)),
                _ => c.push(self.t(y)),
            }
        }
        r("catchClause", c)
    }

    fn resource_spec(&self, x: Node) -> J {
        let k = ch(x);
        let last_res = k.iter().rposition(|y| y.kind() == "resource").unwrap_or(0);
        let mut c = vec![self.t(k[0])];
        let mut res = Vec::new();
        for (i, &y) in k.iter().enumerate().take(k.len() - 1).skip(1) {
            match y.kind() {
                "resource" => res.push(self.resource(y)),
                ";" if i < last_res => res.push(self.t(y)),
                _ => {
                    c.push(r("resources", std::mem::take(&mut res)));
                    c.push(self.t(y));
                }
            }
        }
        if !res.is_empty() {
            c.push(r("resources", res));
        }
        c.push(self.t(k[k.len() - 1]));
        r("resourceSpecification", c)
    }

    fn resource(&self, y: Node) -> J {
        let Some(ty) = y.child_by_field_name("type") else {
            return r("resource", vec![self.qualified_name(ch(y)[0])]);
        };
        let mut c: Vec<J> = self.mods(y).into_iter().map(|m| self.varmod(m)).collect();
        let var = self.src.text(ty) == "var";
        let value = y.child_by_field_name("value").unwrap();
        let mut id = Vec::new();
        for z in ch(y) {
            match z.kind() {
                "modifiers" => {}
                _ if z.id() == ty.id() => c.push(if var {
                    self.t(z)
                } else {
                    r("classOrInterfaceType", vec![self.class_type(z)])
                }),
                "dimensions" => self.dims(z, &mut id),
                "=" => {
                    if var {
                        c.append(&mut id);
                    } else {
                        c.push(r("variableDeclaratorId", std::mem::take(&mut id)));
                    }
                    c.push(self.t(z));
                }
                _ if z.id() == value.id() => c.push(self.ex(z)),
                _ => id.push(self.ident(z)),
            }
        }
        r("resource", c)
    }

    // --- switch ----------------------------------------------------------------------------

    /// Whether ANTLR reads this statement-level switch as `switchExpression` (arrow rules, or
    /// colon labels the old `switchLabel` cannot read, or trailing labels without statements).
    fn switch_as_expression(&self, s: Node) -> bool {
        let body = s.child_by_field_name("body").unwrap();
        let groups: Vec<Node> = ch(body)
            .into_iter()
            .filter(|g| g.kind() != "{" && g.kind() != "}")
            .collect();
        if groups.iter().any(|g| g.kind() == "switch_rule") {
            return true;
        }
        if groups
            .last()
            .is_some_and(|g| ch(*g).last().is_some_and(|l| l.kind() == ":"))
        {
            return true;
        }
        groups.iter().any(|g| {
            ch(*g)
                .into_iter()
                .filter(|l| l.kind() == "switch_label")
                .any(|l| {
                    let lk = ch(l);
                    lk.iter().any(|x| x.kind() == "guard")
                        || lk.iter().filter(|x| x.kind() == ",").count() > 0
                        || lk
                            .iter()
                            .any(|x| x.kind() == "pattern" && ch(*x)[0].kind() == "record_pattern")
                })
        })
    }

    fn switch_head<'t>(&self, s: Node<'t>, c: &mut Vec<J>) -> Vec<Node<'t>> {
        let k = ch(s);
        c.push(self.t(k[0]));
        self.paren(k[1], c);
        let body = ch(k[2]);
        c.push(self.t(body[0]));
        body[1..body.len() - 1].to_vec()
    }

    fn switch_statement(&self, s: Node, c: &mut Vec<J>) {
        let groups = self.switch_head(s, c);
        // tree-sitter makes a group of each label without statements; ANTLR's
        // `(switchLabel ':')+ blockStatement+` puts them in the group of the next statements.
        let mut gc = Vec::new();
        for g in groups {
            let mut stmts = Vec::new();
            for x in ch(g) {
                match x.kind() {
                    "switch_label" => gc.push(self.old_label(x)),
                    ":" => gc.push(self.t(x)),
                    _ => stmts.push(x),
                }
            }
            if !stmts.is_empty() {
                gc.extend(self.block_statements(&stmts));
                c.push(r("switchBlockStatementGroup", std::mem::take(&mut gc)));
            }
        }
        let body = s.child_by_field_name("body").unwrap();
        c.push(self.t(ch(body).last().copied().unwrap()));
    }

    fn old_label(&self, l: Node) -> J {
        let k = ch(l);
        let mut c = vec![self.t(k[0])];
        if let Some(&x) = k.get(1) {
            if x.kind() == "pattern" {
                let tp = ch(ch(x)[0]);
                c.push(self.type_type(tp[0]));
                c.push(self.ident(tp[1]));
            } else {
                c.push(self.ex(x));
            }
        }
        r("switchLabel", c)
    }

    fn switch_expression(&self, s: Node) -> Vec<J> {
        let mut c = Vec::new();
        let groups = self.switch_head(s, &mut c);
        for g in groups {
            let gk = ch(g);
            if g.kind() == "switch_rule" {
                let mut rc = self.new_label(gk[0]);
                rc.push(self.t(gk[1]));
                let out = gk[2];
                rc.push(if out.kind() == "block" {
                    r("switchRuleOutcome", vec![self.block(out)])
                } else {
                    r(
                        "switchRuleOutcome",
                        vec![r("blockStatement", vec![self.statement(out)])],
                    )
                });
                c.push(r("switchLabeledRule", rc));
                continue;
            }
            // Colon labels: each label is a rule; the statements go to the last one.
            let labels: Vec<usize> = gk
                .iter()
                .enumerate()
                .filter(|(_, x)| x.kind() == "switch_label")
                .map(|(i, _)| i)
                .collect();
            let stmts_from = gk
                .iter()
                .rposition(|x| x.kind() == ":")
                .map_or(gk.len(), |i| i + 1);
            for (n, &li) in labels.iter().enumerate() {
                let mut rc = self.new_label(gk[li]);
                rc.push(self.t(gk[li + 1]));
                if n + 1 < labels.len() {
                    rc.push(self.empty("switchRuleOutcome", gk[li + 1].end_byte()));
                } else {
                    let stmts = &gk[stmts_from..];
                    rc.push(if stmts.is_empty() {
                        self.empty("switchRuleOutcome", gk[li + 1].end_byte())
                    } else if stmts.len() == 1 && stmts[0].kind() == "block" {
                        r("switchRuleOutcome", vec![self.block(stmts[0])])
                    } else {
                        r("switchRuleOutcome", self.block_statements(stmts))
                    });
                }
                c.push(r("switchLabeledRule", rc));
            }
        }
        let body = s.child_by_field_name("body").unwrap();
        c.push(self.t(ch(body).last().copied().unwrap()));
        c
    }

    fn new_label(&self, l: Node) -> Vec<J> {
        let k = ch(l);
        let mut c = vec![self.t(k[0])];
        if k.len() == 1 {
            return c;
        }
        if k[1].kind() == "pattern" {
            c.push(r("casePattern", vec![self.pattern(ch(k[1])[0])]));
        } else {
            let list = k[1..]
                .iter()
                .take_while(|x| x.kind() != "guard")
                .map(|&x| {
                    if x.kind() == "," {
                        self.t(x)
                    } else {
                        self.ex(x)
                    }
                })
                .collect();
            c.push(r("expressionList", list));
        }
        if let Some(&g) = k.iter().find(|x| x.kind() == "guard") {
            let gk = ch(g);
            c.push(r("guard", vec![self.t(gk[0]), self.ex(gk[1])]));
        }
        c
    }

    // --- patterns --------------------------------------------------------------------------

    fn pattern(&self, p: Node) -> J {
        match p.kind() {
            "record_pattern" => {
                let k = ch(p);
                let mut c = vec![self.type_type(k[0])];
                let body = ch(k[1]);
                c.push(self.t(body[0]));
                if body.len() > 2 {
                    let comps = body[1..body.len() - 1]
                        .iter()
                        .map(|&x| match x.kind() {
                            "," => self.t(x),
                            "record_pattern" => r("componentPattern", vec![self.pattern(x)]),
                            _ => r("componentPattern", vec![self.pattern(x)]),
                        })
                        .collect();
                    c.push(r("componentPatternList", comps));
                }
                c.push(self.t(body[body.len() - 1]));
                r("pattern", c)
            }
            "underscore_pattern" => r("pattern", vec![self.raw(p)]),
            _ => {
                // type_pattern or record_pattern_component: a type and a name.
                let k = ch(p);
                if k.len() == 1 {
                    return r("pattern", vec![self.raw(k[0])]);
                }
                self.type_pattern(None, k[0], k[1])
            }
        }
    }

    fn type_pattern(&self, fin: Option<Node>, ty: Node, name: Node) -> J {
        let mut c: Vec<J> = fin.into_iter().map(|f| self.varmod(f)).collect();
        if ty.kind() == "annotated_type" {
            let parts = ch(ty);
            c.extend(parts[..parts.len() - 1].iter().map(|&a| self.varmod(a)));
            c.push(self.type_type(parts[parts.len() - 1]));
        } else if self.src.text(ty) == "var" {
            c.push(self.t(ty));
        } else {
            c.push(self.type_type(ty));
        }
        let id = r("variableDeclaratorId", vec![self.ident(name)]);
        c.push(r(
            "variableDeclarators",
            vec![r("variableDeclarator", vec![id])],
        ));
        r("pattern", c)
    }

    // --- expressions -----------------------------------------------------------------------

    fn prim(&self, c: Vec<J>) -> J {
        r("expression", vec![r("primary", c)])
    }

    fn literal(&self, n: Node) -> J {
        let inner = match n.kind() {
            "decimal_integer_literal"
            | "hex_integer_literal"
            | "octal_integer_literal"
            | "binary_integer_literal" => r("integerLiteral", vec![self.t(n)]),
            "decimal_floating_point_literal" | "hex_floating_point_literal" => {
                r("floatLiteral", vec![self.t(n)])
            }
            _ => self.t(n),
        };
        r("literal", vec![inner])
    }

    fn arguments(&self, n: Node) -> J {
        let k = ch(n);
        let mut c = vec![self.t(k[0])];
        if k.len() > 2 {
            c.push(self.expression_list(&k[1..k.len() - 1]));
        }
        c.push(self.t(k[k.len() - 1]));
        r("arguments", c)
    }

    fn expression_list(&self, k: &[Node]) -> J {
        r(
            "expressionList",
            k.iter()
                .map(|&x| {
                    if x.kind() == "," {
                        self.t(x)
                    } else {
                        self.ex(x)
                    }
                })
                .collect(),
        )
    }

    fn ex(&self, n: Node) -> J {
        let k = ch(n);
        match n.kind() {
            "identifier" | "type_identifier" => self.prim(vec![self.ident(n)]),
            "decimal_integer_literal"
            | "hex_integer_literal"
            | "octal_integer_literal"
            | "binary_integer_literal"
            | "decimal_floating_point_literal"
            | "hex_floating_point_literal"
            | "true"
            | "false"
            | "character_literal"
            | "string_literal"
            | "null_literal" => self.prim(vec![self.literal(n)]),
            "this" | "super" => self.prim(vec![self.t(n)]),
            "parenthesized_expression" => {
                self.prim(vec![self.t(k[0]), self.ex(k[1]), self.t(k[2])])
            }
            "class_literal" => self.prim(vec![self.type_or_void(k[0]), self.t(k[1]), self.t(k[2])]),
            "binary_expression" => {
                let mut c = vec![self.ex(k[0])];
                c.extend(self.op(k[1]));
                c.push(self.ex(k[2]));
                r("expression", c)
            }
            "assignment_expression" | "ternary_expression" => {
                let c = k
                    .iter()
                    .map(|&x| if x.is_named() { self.ex(x) } else { self.t(x) })
                    .collect();
                r("expression", c)
            }
            "unary_expression" | "update_expression" => {
                let c = k
                    .iter()
                    .map(|&x| if x.is_named() { self.ex(x) } else { self.t(x) })
                    .collect();
                r("expression", c)
            }
            "cast_expression" => {
                let mut c = vec![self.t(k[0])];
                for (i, &x) in k.iter().enumerate().skip(1) {
                    match x.kind() {
                        "&" | ")" => c.push(self.t(x)),
                        _ if i == k.len() - 1 => c.push(self.ex(x)),
                        "annotated_type" if i == 1 => {
                            let parts = ch(x);
                            c.extend(parts[..parts.len() - 1].iter().map(|&a| self.annotation(a)));
                            c.push(self.type_type(parts[parts.len() - 1]));
                        }
                        _ => c.push(self.type_type(x)),
                    }
                }
                r("expression", c)
            }
            "instanceof_expression" => {
                let mut c = vec![self.ex(k[0]), self.t(k[1])];
                let fin = k.iter().find(|x| x.kind() == "final").copied();
                if let Some(p) = n.child_by_field_name("pattern") {
                    c.push(self.pattern(p));
                } else {
                    let ty = n.child_by_field_name("right").unwrap();
                    match n.child_by_field_name("name") {
                        // `typeType` is the first alternative and its classType loop takes the name
                        // as one more typeIdentifier, so ANTLR never reaches `pattern` here.
                        Some(name)
                            if fin.is_none()
                                && matches!(
                                    ty.kind(),
                                    "type_identifier" | "scoped_type_identifier" | "generic_type"
                                )
                                && !matches!(
                                    self.src.text(name),
                                    "var" | "yield" | "record" | "permits" | "when"
                                ) =>
                        {
                            let J::R(_, mut tt) = self.type_type(ty) else {
                                unreachable!()
                            };
                            if let Some(J::R(_, coit)) = tt.last_mut()
                                && let Some(J::R(_, ct)) = coit.last_mut()
                            {
                                ct.push(r("typeIdentifier", vec![self.t(name)]));
                            }
                            c.push(r("typeType", tt));
                        }
                        Some(name) => c.push(self.type_pattern(fin, ty, name)),
                        None => c.push(self.type_type(ty)),
                    }
                }
                r("expression", c)
            }
            "lambda_expression" => r("expression", vec![self.lambda(n)]),
            "switch_expression" => r(
                "expression",
                vec![r("switchExpression", self.switch_expression(n))],
            ),
            "field_access" => self.field_access(n),
            "array_access" => r(
                "expression",
                vec![self.ex(k[0]), self.t(k[1]), self.ex(k[2]), self.t(k[3])],
            ),
            "method_invocation" => self.method_invocation(n),
            "method_reference" => self.method_reference(n),
            "object_creation_expression" => self.object_creation(n),
            "array_creation_expression" => self.array_creation(n),
            "scoped_type_identifier" | "scoped_identifier" => {
                let last = k[k.len() - 1];
                let name = if matches!(self.src.text(last), "super" | "this") {
                    self.t(last)
                } else {
                    self.ident(last)
                };
                r("expression", vec![self.ex(k[0]), self.t(k[1]), name])
            }
            _ => r("expression", vec![self.raw(n)]),
        }
    }

    fn left(&self, obj: Node) -> J {
        if obj.kind() == "super" {
            self.prim(vec![self.t(obj)])
        } else {
            self.ex(obj)
        }
    }

    fn field_access(&self, n: Node) -> J {
        let k = ch(n);
        let obj = n.child_by_field_name("object").unwrap();
        let field = n.child_by_field_name("field").unwrap();
        let mut c = vec![self.left(obj)];
        if k.len() == 5 {
            // object . super . field
            c.push(self.t(k[1]));
            c.push(self.t(k[2]));
            c.push(r("superSuffix", vec![self.t(k[3]), self.ident(field)]));
        } else {
            c.push(self.t(k[1]));
            c.push(if matches!(field.kind(), "this" | "super") {
                self.t(field)
            } else {
                self.ident(field)
            });
        }
        r("expression", c)
    }

    fn method_invocation(&self, n: Node) -> J {
        let k = ch(n);
        let name = n.child_by_field_name("name").unwrap();
        let args = self.arguments(n.child_by_field_name("arguments").unwrap());
        let Some(obj) = n.child_by_field_name("object") else {
            return r(
                "expression",
                vec![r("methodCall", vec![self.ident(name), args])],
            );
        };
        let targs = n.child_by_field_name("type_arguments");
        let mut c = vec![self.left(obj), self.t(k[1])];
        let dot_super = k.iter().skip(2).position(|x| x.kind() == "super");
        if let Some(i) = dot_super {
            let i = i + 2;
            c.push(self.t(k[i]));
            let mut s = vec![self.t(k[i + 1])];
            if let Some(ta) = targs {
                s.push(self.type_arguments(ta));
            }
            s.push(self.ident(name));
            s.push(args);
            c.push(r("superSuffix", s));
        } else if let Some(ta) = targs {
            c.push(r(
                "explicitGenericInvocation",
                vec![
                    self.non_wildcard(ta),
                    r(
                        "explicitGenericInvocationSuffix",
                        vec![self.ident(name), args],
                    ),
                ],
            ));
        } else {
            c.push(r("methodCall", vec![self.ident(name), args]));
        }
        r("expression", c)
    }

    fn method_reference(&self, n: Node) -> J {
        let k = ch(n);
        let target = k[0];
        let is_new = k[k.len() - 1].kind() == "new";
        let mut c = Vec::new();
        let type_form = is_new
            || matches!(
                target.kind(),
                "generic_type"
                    | "array_type"
                    | "integral_type"
                    | "floating_point_type"
                    | "boolean_type"
                    | "annotated_type"
            );
        if type_form {
            c.push(self.type_type(target));
        } else {
            c.push(self.left(target));
        }
        for &x in &k[1..] {
            c.push(match x.kind() {
                "type_arguments" => self.type_arguments(x),
                "identifier" => self.ident(x),
                _ => self.t(x),
            });
        }
        r("expression", c)
    }

    fn object_creation(&self, n: Node) -> J {
        let k = ch(n);
        let new_at = k.iter().position(|x| x.kind() == "new").unwrap();
        let ty = n.child_by_field_name("type").unwrap();
        let args = self.arguments(n.child_by_field_name("arguments").unwrap());
        let body = k
            .iter()
            .find(|x| x.kind() == "class_body")
            .map(|&b| self.class_body(b));
        let mut rest = vec![args];
        rest.extend(body);
        let class_rest = r("classCreatorRest", rest);
        let mut pre = Vec::new();
        for &x in &k[new_at + 1..] {
            if x.id() == ty.id() {
                break;
            }
            pre.push(if x.kind() == "type_arguments" {
                self.non_wildcard(x)
            } else {
                self.annotation(x)
            });
        }
        if new_at == 0 {
            let mut c = pre;
            c.push(self.created_name(ty));
            c.push(class_rest);
            return r("expression", vec![self.t(k[0]), r("creator", c)]);
        }
        let mut c = vec![self.ex(k[0]), self.t(k[1]), self.t(k[new_at])];
        c.extend(pre);
        let mut inner = Vec::new();
        let tk = ch(ty);
        if ty.kind() == "generic_type" {
            inner.push(self.ident(tk[0]));
            let ta = ch(tk[1]);
            inner.push(if ta.len() == 2 {
                r(
                    "nonWildcardTypeArgumentsOrDiamond",
                    vec![self.t(ta[0]), self.t(ta[1])],
                )
            } else {
                r(
                    "nonWildcardTypeArgumentsOrDiamond",
                    vec![self.non_wildcard(tk[1])],
                )
            });
        } else {
            inner.push(self.ident(ty));
        }
        inner.push(class_rest);
        c.push(r("innerCreator", inner));
        r("expression", c)
    }

    fn created_name(&self, ty: Node) -> J {
        if matches!(
            ty.kind(),
            "integral_type" | "floating_point_type" | "boolean_type"
        ) {
            return r("createdName", vec![r("primitiveType", vec![self.t(ty)])]);
        }
        let mut segs = Vec::new();
        self.segs(ty, &mut segs);
        let mut c = Vec::new();
        for s in segs {
            if let Some(d) = s.dot {
                c.push(self.t(d));
            }
            c.push(self.ident(s.id));
            if let Some(ta) = s.targs {
                let tk = ch(ta);
                c.push(if tk.len() == 2 {
                    r("typeArgumentsOrDiamond", vec![self.t(tk[0]), self.t(tk[1])])
                } else {
                    r("typeArgumentsOrDiamond", vec![self.type_arguments(ta)])
                });
            }
        }
        r("createdName", c)
    }

    fn array_creation(&self, n: Node) -> J {
        let k = ch(n);
        let ty = n.child_by_field_name("type").unwrap();
        let mut creator = Vec::new();
        let mut rest = Vec::new();
        let mut seen = false;
        for &x in &k[1..] {
            if x.id() == ty.id() {
                creator.push(self.created_name(x));
                seen = true;
                continue;
            }
            match x.kind() {
                _ if !seen => creator.push(self.annotation(x)),
                "dimensions_expr" => {
                    for d in ch(x) {
                        rest.push(match d.kind() {
                            "[" | "]" => self.t(d),
                            _ if is_annotation(d) => self.annotation(d),
                            _ => self.ex(d),
                        });
                    }
                }
                "dimensions" => self.dims(x, &mut rest),
                _ => rest.push(self.array_initializer(x)),
            }
        }
        creator.push(r("arrayCreatorRest", rest));
        r("expression", vec![self.t(k[0]), r("creator", creator)])
    }

    fn lambda(&self, n: Node) -> J {
        let k = ch(n);
        let p = k[0];
        let params = match p.kind() {
            "inferred_parameters" => ch(p)
                .into_iter()
                .map(|x| {
                    if x.is_named() {
                        self.ident(x)
                    } else {
                        self.t(x)
                    }
                })
                .collect(),
            "formal_parameters" => {
                let pk = ch(p);
                let items = &pk[1..pk.len() - 1];
                let mut c = vec![self.t(pk[0])];
                if !items.is_empty() {
                    let all_var = items.iter().filter(|x| x.kind() != ",").all(|x| {
                        x.child_by_field_name("type")
                            .is_some_and(|t| self.src.text(t) == "var")
                    });
                    if all_var {
                        let list = items
                            .iter()
                            .map(|&x| {
                                if x.kind() == "," {
                                    return self.t(x);
                                }
                                let mut lc: Vec<J> =
                                    self.mods(x).into_iter().map(|m| self.varmod(m)).collect();
                                for y in ch(x) {
                                    match y.kind() {
                                        "modifiers" => {}
                                        "type_identifier" => lc.push(self.t(y)),
                                        _ => lc.push(self.ident(y)),
                                    }
                                }
                                r("lambdaLVTIParameter", lc)
                            })
                            .collect();
                        c.push(r("lambdaLVTIList", list));
                    } else {
                        c.push(self.formal_parameter_list(items));
                    }
                }
                c.push(self.t(pk[pk.len() - 1]));
                c
            }
            _ => vec![self.ident(p)],
        };
        let body = k[2];
        let body = if body.kind() == "block" {
            self.block(body)
        } else {
            self.ex(body)
        };
        r(
            "lambdaExpression",
            vec![
                r("lambdaParameters", params),
                self.t(k[1]),
                r("lambdaBody", vec![body]),
            ],
        )
    }

    /// A node the pass does not know: its leaves under a node of its tree-sitter kind.
    fn raw(&self, n: Node) -> J {
        if n.child_count() == 0 || n.kind() == "string_literal" {
            return self.t(n);
        }
        r("unknown", ch(n).into_iter().map(|c| self.raw(c)).collect())
    }
}
