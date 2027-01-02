//! TypeScript type syntax that tree-sitter-typescript 0.23 does not read (#1033): variance
//! modifiers on type parameters, generic call signatures that follow a member on a new line, and
//! keywords used as names.

#[path = "../../ward-frontend-core/tests/support/dump.rs"]
mod common;

use common::dump;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend_node::infrastructure::typescript::TypeScriptFrontend;

fn parse(text: &str) -> (SyntaxNode, usize) {
    let unit = SourceUnit::new("m.ts", AnalysisLanguage::TypeScript, text).unwrap();
    let parsed = TypeScriptFrontend.parse(&unit);
    (parsed.tree, parsed.diagnostics.len())
}

fn collect<'t>(node: &'t SyntaxNode, kind: &str, out: &mut Vec<&'t SyntaxNode>) {
    if node.kind == kind {
        out.push(node);
    }
    node.children.iter().for_each(|child| collect(child, kind, out));
}

/// The number of `kind` nodes in the tree of `text`, which must parse.
fn count(text: &str, kind: &str) -> usize {
    let (tree, findings) = parse(text);
    assert_eq!(findings, 0, "syntax finding in:\n{text}");
    let mut found = Vec::new();
    collect(&tree, kind, &mut found);
    found.len()
}

#[test]
fn variance_modifiers_of_interfaces_classes_and_aliases_parse() {
    assert_eq!(count("interface Box<in out T> {}", "varianceModifier"), 2);
    assert_eq!(count("class Sink<in T> {}\nclass Source<out T> {}", "varianceModifier"), 2);
    assert_eq!(count("type Pair<out A, in B> = [A, B];", "varianceModifier"), 2);
    assert_eq!(count("interface W<in T = never, out U = unknown> {}", "varianceModifier"), 2);
}

#[test]
fn variance_modifiers_on_lines_of_their_own_and_after_comments_parse() {
    let text = "export interface Shape<\n  /** note: out of range */\n  out O = unknown,\n  in I = never,\n> extends Base<O> {}\n";
    assert_eq!(count(text, "varianceModifier"), 2);
}

#[test]
fn a_variance_word_in_an_expression_is_no_modifier() {
    let text = "const a = 1 < 2, b = 'in' in {};\ninterface K<T> {}\n";
    assert_eq!(count(text, "varianceModifier"), 0);
}

#[test]
fn generic_call_and_construct_signatures_parse() {
    assert_eq!(count("interface F { <T>(x: T): T }", "callSignature"), 1);
    assert_eq!(count("type X = { <T>(x: T): T; new <T>(x: T): Foo<T> };", "constructSignature"), 1);
}

#[test]
fn a_generic_call_signature_on_the_line_after_another_member_parses() {
    let text = "interface Get<E> {\n  <K extends keyof E['v']>(key: K): E['v'][K]\n  <K extends keyof M>(key: K): M[K]\n}\n";
    assert_eq!(count(text, "callSignature"), 2);
    let after_comment = "interface H {\n  (a: string): void\n  // second\n  <T>(a: T): T\n}\n";
    assert_eq!(count(after_comment, "callSignature"), 2);
}

#[test]
fn a_broken_generic_signature_still_gives_a_syntax_finding() {
    assert_eq!(parse("interface F {\n  (a: string): void\n  <T(a: T): T\n}\n").1, 1);
}

#[test]
fn an_import_type_with_member_access_parses_in_every_type_position() {
    let sources = [
        "interface Props { slots?: import('./b').Slot[] }\n",
        "const held: import('node:http').ServerResponse[] = [];\n",
        "let a: import('m').T;\n",
        "let a: import('m').T[];\n",
        "let a: import('m').T[][];\n",
        "let a: import('m').Box<string>;\n",
        "let a: import('m').Box<string>[];\n",
        "let a: import('m').ns.T;\n",
        "let a: import('m').ns.T[];\n",
        "let a: typeof import('m');\n",
        "let a: typeof import('m').x;\n",
        "let a: import('m');\n",
        "let a: import('m')[];\n",
        "let a: import('m').T | undefined;\n",
        "let a: Array<import('m').T[]>;\n",
        "function f(x: import('m').T[], y?: import('m').U[]): import('m').V[] { return []; }\n",
        "type A = import('m').T[];\n",
        "class C { p: import('m').T[] = []; q?: import('m').T[]; }\n",
        "interface I { m(x: import('m').T[]): import('m').U[]; readonly r: readonly import('m').T[] }\n",
        "let a: Promise<import('m').T[]>;\n",
    ];
    let failing: Vec<&str> = sources.into_iter().filter(|source| parse(source).1 != 0).collect();
    assert!(failing.is_empty(), "syntax findings in:\n{}", failing.join(""));
}

#[test]
fn an_import_type_with_an_array_suffix_keeps_its_import_type_node() {
    for source in [
        "let a: import('m').T[];\n",
        "let a: import('m').T[][];\n",
        "let a: import('m').ns.T[];\n",
        "let a: import('m').Box<string>[];\n",
        "let a: import('m')[];\n",
        "let a: Array<import('m').T[]>;\n",
    ] {
        assert_eq!(count(source, "importType"), 1, "{source}");
    }
}

#[test]
fn a_shorthand_ambient_module_takes_its_semicolon_as_its_end() {
    for text in ["declare module 'x';\n", "declare module 'a/*';\ninterface I {}\n", "declare module \"y\" ;\n"] {
        assert_eq!(count(text, "emptyStatement_"), 0, "{text}");
        assert_eq!(count(text, "eos"), 1, "{text}");
    }
    assert_eq!(count("declare module 'x';\n;\n", "emptyStatement_"), 1, "a second `;` stays empty");
    assert_eq!(count("declare module 'x' { }\n;\n", "emptyStatement_"), 1, "a module with a body takes no `;`");
}

/// The tree of `text` read as `name`, with the wrapper nodes of a word left out, so a word and a
/// plain name of the same length give the same lines.
fn shape(name: &str, text: &str, words: &[&str]) -> Vec<String> {
    let tree = TypeScriptFrontend::shape_text(text, name.ends_with(".tsx")).unwrap_or_else(|at| panic!("syntax error at {at:?} in:\n{text}"));
    let mut out = String::new();
    dump(&tree, 0, &mut out);
    out.lines()
        .map(str::trim_start)
        .filter(|line| !["identifier ", "reservedWord ", "keyword "].iter().any(|wrapper| line.starts_with(wrapper)))
        .map(|line| words.iter().fold(line.to_owned(), |line, word| line.replace(&format!("'{word}' "), "Identifier ")))
        .collect()
}

/// Checks that `template` gives the tree it gives with a plain name in each place of an `@word`.
/// The plain names need no repair, so the other words of the template keep their meaning.
fn assert_read_as_names(file: &str, template: &str) {
    let mut source = String::new();
    let mut reference = String::new();
    let mut words = Vec::new();
    for (index, piece) in template.split('@').enumerate() {
        let end = if index == 0 { 0 } else { piece.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(piece.len()) };
        if end > 0 {
            words.push(&piece[..end]);
        }
        source.push_str(piece);
        reference.push_str(&"q".repeat(end));
        reference.push_str(&piece[end..]);
    }
    assert_eq!(shape(file, &source, &words), shape(file, &reference, &words), "{source}");
}

/// Checks each of `words` in each of `places`, where `@_` stands for the word.
fn assert_each_word_in_each_place(words: &[&str], places: &[&str]) {
    for word in words {
        for place in places {
            assert_read_as_names("m.ts", &place.replace("@_", &format!("@{word}")));
        }
    }
}

#[test]
fn a_tuple_element_may_be_labelled_by_a_keyword() {
    let words = [
        "abstract", "any", "await", "boolean", "delete", "infer", "keyof", "never", "new", "number", "object", "readonly",
        "string", "symbol", "typeof", "undefined", "unique", "unknown", "void", "yield", "in", "of", "type",
    ];
    let places = [
        "type T = [@_: string, other: number];\n",
        "type T = [a: string, @_: string, other: number];\n",
        "type T = [a: string, @_: string];\n",
        "type T = [@_?: string];\n",
        "type T = [a: number, ...@_: string[]];\n",
        "type T = [\n  // the first\n  first: string,\n  /** the next */\n  @_: number,\n];\n",
        "let a: Map<string, [@_: string]>;\n",
        "function f(...args: [@_: string]) {}\n",
    ];
    assert_each_word_in_each_place(&words, &places);
}

#[test]
fn a_member_may_be_named_abstract_or_accessor() {
    let places = [
        "type P = { @_: Set<string>; other: number };\n",
        "type P = { @_?: Set<string> };\n",
        "interface P { readonly @_: string }\n",
        "interface P { @_(): void; other: number }\n",
        "interface P { @_<T>(a: T): T }\n",
        "interface P {\n  name: string\n  @_: string\n}\n",
        "class C {\n  @_?: string\n}\n",
        "class C {\n  readonly @_: string = ''\n  run() {}\n}\n",
        "declare class C {\n  @_(): void\n}\n",
    ];
    assert_each_word_in_each_place(&["abstract", "accessor"], &places);
}

#[test]
fn a_member_named_in_or_instanceof_may_follow_a_member_with_no_separator() {
    let members = ["@_: string", "@_?: string", "@_(): void", "@_<T>(a: T): T", "/** d */ @_: string"];
    let owners = ["type P = ", "interface P ", "class P ", "declare class P "];
    for member in members {
        for owner in owners {
            let body = if owner == "class P " { member.replace("void", "void {}").replace("T): T", "T): T { return a }") } else { member.to_owned() };
            let place = format!("{owner}{{\n  name: string\n  {body}\n}}\n");
            assert_each_word_in_each_place(&["in", "instanceof"], &[&place]);
        }
    }
}

#[test]
fn a_variable_named_by_a_keyword_is_compared() {
    let places = [
        "const a = n < @_.length && @_.length > n;\n",
        "const a = n < @_;\n",
        "const a = n <= @_;\n",
        "const a = n < @_(1);\n",
        "const a = n < @_[0];\n",
        "if (n < @_.length) go(@_.size > n);\n",
        "for (let i = 0; i < @_.length; i++) go(@_[i]);\n",
        "while (i < @_.length) i++;\n",
        "const a = n < @_ ? @_.size : 0;\n",
    ];
    let words = ["abstract", "infer", "keyof", "never", "readonly", "unique", "unknown"];
    assert_each_word_in_each_place(&words, &places);
    for word in words {
        assert_read_as_names("m.tsx", &format!("const a = <p>{{n < @{word}.length ? 1 : @{word}.size}}</p>;\n"));
    }
}

#[test]
fn keywords_keep_their_meaning_in_a_file_with_a_repaired_name() {
    let kept = r"declare const key: unique symbol;
type K<T> = keyof T;
type E<T> = T extends Array<infer U> ? U : never;
type R = readonly string[];
type P = [string, number];
type M = Map<never, unknown>;
type N = Array<never> | Set<unknown[]> | Box<keyof (A | B)> | Box<readonly [never]>;
type C<T> = [T] extends [never] ? string : number;
type D<T> = T extends string ? never : unknown;
type I = { [key: string]: number; a: never };
abstract class Base { abstract run(): void; abstract name: string }
const s = new Set<unknown>();
f<never>(s);
g<keyof K, abstract new () => object>();
type T = Array<readonly[A, B]> | Array<keyof(A)> | Foo<unknown[K]> | Box<keyof(A) | B> | Box<keyof(A)[]>;
type U = Pair<readonly[A], keyof(B)> | Box<unknown[K] & V> | Box<unknown[K][number]> | Box<keyof(A) extends B ? 1 : 2>;
";
    let triggers = [
        "const a = n < @never.length;\n",
        "const a = n < @unique.length;\n",
        "type T = [@string: string];\n",
        "type Q = { @abstract: string };\n",
        "type Q = {\n  name: string\n  @in: string\n};\n",
    ];
    for trigger in triggers {
        assert_read_as_names("m.ts", &format!("{trigger}{kept}"));
    }
    assert_read_as_names("m.ts", &format!("{}{kept}", triggers.join("")));
}

#[test]
fn a_generic_signature_takes_its_separator_past_comments_and_strings() {
    let signatures = [
        "type F = {\n  /** first */\n  <const T>(id: T): Map<T, T>\n  /** second */\n  <T>(id: string): Box<T>\n}\n",
        "type F = {\n  /* a block\n     with plain lines, */\n  <A>(a: A): A\n  /* { */\n  <B>(b: B): B\n}\n",
        "type F = {\n  <A>(a: A): A//{\n  <B>(b: B): 'x // y'\n  <C>(c: C): C // {\n  <D>(\n    d: D,\n  ): D\n}\n",
        "type F = {\n  <\n    const A extends (x: A) => void,\n    B = A,\n  >(\n    a: A,\n  ): B\n  <T>(a: T): T\n}\n",
    ];
    for (text, expected) in signatures.into_iter().zip([2, 2, 4, 2]) {
        assert_eq!(count(text, "callSignature"), expected, "{text}");
    }
    let arrow = "interface Lock<in Key> {\n  hold: (key: Key) => void\n}\nconst run =\n  (key: string) =>\n  <A, E>(a: A) =>\n    a\n";
    assert_eq!(count(arrow, "varianceModifier"), 1);
}

#[test]
fn a_jsx_child_that_starts_a_line_takes_no_separator() {
    let jsx = "const a = (\n  <div>\n    Total\n    <b>(all)</b>\n    <br />\n    {count}\n    <p>(n: {count})</p>\n  </div>\n);\nconst more = i < @unique.length;\n";
    assert_read_as_names("m.tsx", jsx);
}

#[test]
fn words_in_strings_comments_and_templates_keep_their_text() {
    let text = "// [never: x]\nconst a = 'n < never.length';\nconst b = `in: ${n < @never.length}`;\nconst c = /n < keyof/;\n";
    assert_read_as_names("m.ts", text);
}

#[test]
fn a_static_index_signature_keeps_its_modifier() {
    let text = "class A {\n  static [key: string]: number;\n  static readonly [key: number]: string;\n  static [name]: string;\n}\n";
    assert_eq!(count(text, "indexMemberDeclaration"), 2);
    assert_eq!(count(text, "'static'"), 3);
}

#[test]
fn a_member_of_an_import_type_parses() {
    let text = "type A = import('./m')['b'];\ntype B = Same<import('./m')[\"b\"], import('./m').C | undefined>;\n";
    assert_eq!(count(text, "importType"), 3);
}
