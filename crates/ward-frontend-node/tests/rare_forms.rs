//! Rare forms that JavaScript or TypeScript accepts and tree-sitter does not read as written
//! (#1397). Each form is compared with the same code in its usual form, which the grammars read
//! without a repair.

use ward_analysis_api::domain::ir::SyntaxNode;
use ward_frontend_node::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};

/// The kind and text of every node below `node`, without the `;` tokens, the empty ends of
/// statements and the comments.
fn outline(node: &SyntaxNode, out: &mut Vec<String>) {
    if ["';'", "eos", "comment"].contains(&node.kind.as_str()) {
        return;
    }
    out.push(format!("{} {}", node.kind, node.fields.get("text").map_or("", String::as_str)));
    node.children.iter().for_each(|child| outline(child, out));
}

fn javascript(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    outline(&JavaScriptFrontend::shape_text(text).unwrap_or_else(|at| panic!("syntax error at {at:?} in:\n{text}")), &mut out);
    out
}

fn typescript(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for jsx in [false, true] {
        let tree = TypeScriptFrontend::shape_text(text, jsx).unwrap_or_else(|at| panic!("syntax error at {at:?} in:\n{text}"));
        outline(&tree, &mut out);
    }
    out
}

fn assert_javascript(pairs: &[(&str, &str)]) {
    for (text, usual) in pairs {
        assert_eq!(javascript(text), javascript(usual), "in:\n{text}");
    }
}

fn assert_typescript(pairs: &[(&str, &str)]) {
    for (text, usual) in pairs {
        assert_eq!(typescript(text), typescript(usual), "in:\n{text}");
    }
}

/// The tree of `text` with the name `from` in place of each word `to`.
fn renamed(text: &str, from: &str, to: &str) -> Vec<String> {
    javascript(text).iter().map(|line| line.replace(&format!("Identifier {from}"), &format!("'{to}' {to}"))).collect()
}

#[test]
fn an_assignment_target_in_a_pattern_may_have_parentheses() {
    assert_javascript(&[
        ("[(a)] = b;", "[a] = b;"),
        ("[((a.b)), c] = d;", "[a.b, c] = d;"),
        ("[...(a[0])] = b;", "[...a[0]] = b;"),
        ("({ a: (b.c) } = d);", "({ a: b.c } = d);"),
        ("({ a: (b) = (c.d) } = e);", "({ a: b = (c.d) } = e);"),
        ("[[(a) = 1]] = b;", "[[a = 1]] = b;"),
        ("for ([(a)] of b);", "for ([a] of b);"),
        ("(a = [(b)] = 1) => {};", "(a = [b] = 1) => {};"),
    ]);
}

#[test]
fn the_parentheses_of_a_value_stay() {
    let tree = javascript("[(a)] = [(b)];").join("\n");
    assert_eq!(tree.matches("'(' (").count(), 1, "{tree}");
}

#[test]
fn yield_and_await_are_names_outside_their_functions() {
    for word in ["yield", "await"] {
        for form in ["function f(w) { return w; }", "function f(...w) {}", "(w) => w;", "var { a: w } = b;", "var w = 1;", "[w] = a;"] {
            // The grammar has `await` as a keyword only, also where it is a name.
            let found: Vec<String> = javascript(&form.replace('w', word)).into_iter().map(|line| line.replace("keyword ", "identifier ")).collect();
            assert_eq!(found, renamed(&form.replace('w', "name"), "name", word), "{form} with {word}");
        }
    }
    let nested = "function* g() { yield /a/; var f = function (yield) { return yield; }; yield 1; }";
    let usual = "function* g() { yield /a/; var f = function (name) { return name; }; yield 1; }";
    assert_eq!(javascript(nested), renamed(usual, "name", "yield"));
}

#[test]
fn yield_and_await_stay_operators_in_their_functions() {
    let broken = "let\nif (a) {}\n";
    for text in [
        "function* g() { yield a; (yield); yield* b; }",
        "async function f() { const g = (a) => a.b\n  await h()\n}",
        "class A { async m() { await a; } *n() { yield a; } async *[o]() { yield await a; } }",
        "const f = async (a) => await a;",
        "const f = async a => { await a; };",
        "const o = { async m() { if (a) { await b; } }, *n() { yield a; } };",
    ] {
        let both = javascript(&format!("{broken}{text}"));
        assert!(both.ends_with(&javascript(text)[2..]), "in:\n{text}\n{both:#?}");
    }
}

#[test]
fn let_and_undefined_are_names_where_no_declaration_or_value_stands() {
    assert_javascript(&[
        ("let\nif (a) {}", "let;\nif (a) {}"),
        ("let // note\nthis.a = 1;", "let; // note\nthis.a = 1;"),
        ("let\n{ a } = b;", "let { a } = b;"),
        ("let // note\n[a] = b;", "let [a] = b;"),
        ("let // café */ x\n// ñ\n[a] = 'é';", "let [a] = 'é';"),
    ]);
    for form in ["++w;", "w--;", "w = 1;", "w += 1;"] {
        assert_eq!(javascript(&form.replace('w', "undefined")).len(), javascript(&form.replace('w', "name")).len(), "{form}");
    }
}

#[test]
fn a_line_break_ends_a_jump_an_attribute_clause_or_a_field() {
    assert_javascript(&[
        ("while (a) { if (b) break\n/c/.test(d) }", "while (a) { if (b) break;\n/c/.test(d) }"),
        ("a: while (b) { if (c) continue a\n/import(\"d\")/.test(e) }", "a: while (b) { if (c) continue a;\n/import(\"d\")/.test(e) }"),
        ("import \"m\" with { type: \"json\" }\n[0]", "import \"m\" with { type: \"json\" };\n[0]"),
        ("class A {\n  [a]\n  ['b']\n}", "class A {\n  [a];\n  ['b']\n}"),
        ("class A {\n  get\n  *a() {}\n}", "class A {\n  get;\n  *a() {}\n}"),
        ("class A {\n  a = b\n  [c]\n  get\n  () {}\n}", "class A {\n  a = b[c]\n  get() {}\n}"),
        ("export default function () {} function f() {}", "export default function () {}\nfunction f() {}"),
        ("export default class {} let a;", "export default class {}\nlet a;"),
    ]);
}

#[test]
fn a_line_break_in_a_comment_or_a_lone_carriage_return_ends_a_statement() {
    assert_javascript(&[
        ("a /*\n*/ b;", "a;\nb;"),
        ("{ throw a/* one\ntwo */b; }", "{ throw a;\nb; }"),
        ("a\rb;", "a;\nb;"),
        ("a\u{a0}/* é\n */ b;\nlet\nif ('ñ') {}", "a;\nb;\nlet;\nif ('ñ') {}"),
        ("let\rif (a) {}", "let;\nif (a) {}"),
    ]);
}

#[test]
fn a_no_break_space_may_end_a_line_without_a_semicolon() {
    for blank in ["\u{a0}", " \u{a0} ", "\u{3000}", "\u{feff}"] {
        for end in ["\n", "\r\n", " // note\n"] {
            let text = format!("a(){blank}{end}b = 'é{blank}'{blank}{end}c()\n");
            let usual = format!("a()\nb = 'é{blank}'\nc()\n");
            assert_eq!(javascript(&text), javascript(&usual), "in:\n{text}");
            assert_eq!(typescript(&text), typescript(&usual), "in:\n{text}");
        }
    }
}

#[test]
fn a_blank_outside_ascii_does_not_break_a_repair() {
    let forms = [
        "let_\nif (a) {}", "let_\n[a] = b;", "break_\n/a/.test(b)", "a_/* b\n*/_c", "class A {\n_[a]_\n_['b']\n_get_\n_() {}\n_}",
        "import \"m\"_\n_[0]", "export default function () {}_function f() {}", "export_\n_default_a;", "let a = b as T_\n_`c`;",
        "foo (a)_{\n_}", "declare const a: 1_\n_-1;", "import type_from_from_\"m\"_\n", "<!--_a\n_-->_b\n", "var a_=_(_[_(_b_)_]_=_c_)_",
        "interface A {\n_a: B_\n_<T>(a: T): T_\n_}",
    ];
    for form in forms {
        for blank in ["\u{a0}", "\u{feff}\u{3000}", " \u{a0}", "\u{a0} "] {
            // Whether a form is valid in both languages does not matter: none may stop the parser.
            let text = form.replace('_', blank);
            std::hint::black_box(JavaScriptFrontend::shape_text(&text).is_ok());
            std::hint::black_box(JavaScriptFrontend::shape_text(&format!("let\nif (a) {{}}\n{text}")).is_ok());
            std::hint::black_box(TypeScriptFrontend::shape_text(&text, false).is_ok());
        }
    }
}

#[test]
fn an_html_comment_is_a_comment_in_a_script() {
    assert_javascript(&[
        ("var a = 1 <!-- b c\n;\n--> d e\nf = a;", "var a = 1\n;\nf = a;"),
        ("let <!-- a\n<!-- b\n--> c\n{d} = e;", "let {d} = e;"),
        ("a = \"<!-- b\"\nlet\nif (c) {}", "a = \"<!-- b\";\nlet;\nif (c) {}"),
    ]);
}

#[test]
fn a_for_header_may_use_contextual_words_as_names() {
    assert_javascript(&[
        ("for (using of a);", "for (using of a );"),
        ("for (var a = b in c);", "for (var a = 1 in c);"),
    ]);
    for text in ["for (using of of);", "for await (using of of);", "for (using.a of of);", "for (async of => {};;);"] {
        javascript(text);
    }
    let tree = javascript("for (using of of);").join("\n");
    assert_eq!(tree.matches("'of' of").count(), 2, "{tree}");
}

#[test]
fn literals_calls_and_module_names_keep_their_text() {
    for (text, line) in [
        ("async function f() { await /=/g; }", "RegularExpressionLiteral /=/g"),
        ("07.a;", "OctalIntegerLiteral 07"),
        ("f() = 1;", "'=' ="),
        ("f() += 1;", "'+=' +="),
        ("export * as function from \"m\";", "'function' function"),
    ] {
        assert!(javascript(text).contains(&line.to_owned()), "{text}: {:#?}", javascript(text));
    }
}

#[test]
fn the_comments_of_a_repaired_file_stay() {
    fn comments(node: &SyntaxNode, out: &mut Vec<String>) {
        if node.kind == "comment" {
            out.extend(node.fields.get("text").cloned());
        }
        node.children.iter().for_each(|child| comments(child, out));
    }
    let tree = JavaScriptFrontend::shape_text("let // one\n[a] = b; c/* two\n*/ d;\nif (e) {}\n<!-- three\nlet\nif (f) {}").expect("shapes");
    let mut found = Vec::new();
    comments(&tree, &mut found);
    assert_eq!(found, ["// one", "/* two\n*/", "<!-- three"]);
}

#[test]
fn broken_javascript_stays_a_syntax_error() {
    for text in ["let = ;", "[(a + b)] = c;", "[(a)] = ;", "for (var a = 1 in);", "function f( {}", "a b;", "break = 1;", "export default = 1;", "class A { [ }"] {
        assert!(JavaScriptFrontend::shape_text(text).is_err(), "{text}");
    }
}

#[test]
fn typescript_words_are_names_where_no_declaration_stands() {
    let pairs = [
        ("import type w from \"m\";", "from"),
        ("import { type w } from \"m\";", "as"),
        ("import { type w as a } from \"m\";", "as"),
        ("w;", "abstract"),
        ("w = 1;", "abstract"),
        ("async w => w;", "satisfies"),
    ];
    for (form, word) in pairs {
        let usual: Vec<String> = typescript(&form.replace('w', "name")).iter().map(|line| line.replace("Identifier name", &format!("'{word}' {word}"))).collect();
        assert_eq!(typescript(&form.replace('w', word)), usual, "{form} with {word}");
    }
    typescript("function f(async?) { g(async as boolean); }\nasync as => as;\n");
}

#[test]
fn a_line_break_ends_a_typescript_statement_after_a_type() {
    assert_typescript(&[
        ("let a = b as T\n`c`;", "let a = b as T;\n`c`;"),
        ("let a = b satisfies T\n++c;", "let a = b satisfies T;\n++c;"),
        ("declare const a: 1\n-1;", "declare const a: 1;\n-1;"),
        ("declare const a: T\n(b);", "declare const a: T;\n(b);"),
    ]);
}

#[test]
fn an_import_alias_is_a_declaration() {
    let alias = typescript("import a = b.c;");
    assert!(alias.iter().any(|line| line.starts_with("importEqualsDeclaration")), "{alias:#?}");
    assert_eq!(typescript("import type a = b.c;"), alias);
}

#[test]
fn rare_types_keep_every_word() {
    let modifiers = typescript("class A<const in out T> {}");
    for word in ["'const' const", "'in' in", "'out' out"] {
        assert_eq!(modifiers.iter().filter(|line| *line == word).count(), 2, "{modifiers:#?}");
    }
    assert!(typescript("export default abstract class { a = 1; }").contains(&"'abstract' abstract".to_owned()));
    assert!(typescript("a as bigint < 1;").contains(&"'<' <".to_owned()));
    for text in ["class A { static private a = 0; }", "let a: = 1;", "function f(): number) {}", "import type = ;"] {
        assert!(TypeScriptFrontend::shape_text(text, false).is_err(), "{text}");
    }
}

/// The tokens of the tree, in order and without blanks.
fn written(outline: &[String]) -> String {
    outline.iter().filter(|line| line.starts_with('\'') || !line.ends_with(' ')).map(|line| line.split_once(' ').map_or("", |(_, text)| text)).collect::<String>().replace(' ', "")
}

#[test]
fn a_default_export_needs_no_blank_before_the_next_statement() {
    let exports = ["function(){return a}", "function*(){yield a}", "async function(){await a}", "class{b(){}}", "class A{}", "function f(){}"];
    let statements = ["function g(){return A}", "let c=1;", "f(g(),g())", "class C{}", "/* é */var d", "export{A}"];
    for export in exports {
        for statement in statements {
            let text = format!("init();var A='é';export default {export}{statement}");
            let usual = format!("init();var A='é';export default {export}\n{statement}");
            assert_eq!(javascript(&text), javascript(&usual), "in:\n{text}");
            assert_eq!(typescript(&text), typescript(&usual), "in:\n{text}");
        }
    }
    // A named one is a declaration, also where the file needs another repair.
    for export in ["class A{}", "function f(){}", "async function*f(){}"] {
        assert_eq!(javascript(&format!("export default {export}let a;for(f()in a);")), javascript(&format!("export default {export}\nlet a;for(f()in a);")));
    }
}

#[test]
fn a_loop_may_assign_to_a_call_in_sloppy_code() {
    for target in ["f()", "async()", "a.b(c, 'é')", "a[0]()", "f()()", "this.f(...a)", "(f())"] {
        for word in ["in", "of"] {
            let text = format!("for ({target} {word} [1]) {{ a; }} b;");
            let tree = javascript(&text);
            assert_eq!(written(&tree), text.replace([' ', ';'], "") + "<EOF>", "{tree:#?}");
            assert!(tree.iter().any(|line| line.starts_with("arguments")), "{tree:#?}");
            assert!(!tree.iter().any(|line| line.contains('_')), "{tree:#?}");
        }
    }
    for text in ["for (f() + 1 of a);", "for (new f() of a);", "for (a, f() of b);", "for (f(), 1);", "for (let f() of a);"] {
        assert!(JavaScriptFrontend::shape_text(text).is_err(), "{text}");
    }
}

#[test]
fn a_sign_the_parser_adds_moves_no_node() {
    fn ends(node: &SyntaxNode, out: &mut Vec<(usize, usize, String)>) {
        if let Some(text) = node.fields.get("text").filter(|text| *text != "<EOF>") {
            out.push((node.span.start_offset(), node.span.end_offset(), text.clone()));
        }
        node.children.iter().for_each(|child| ends(child, out));
    }
    let script = "for (f('é')in a);\nexport default function(){}let b; for (g() of a); /* c */ d;";
    let types = "type A<T> = T extends [infer U extends 'é' ? 1 : 2] ? U : 0;\nexport default class{}let b; /* c */ d;";
    for (text, tree) in [(script, JavaScriptFrontend::shape_text(script)), (types, TypeScriptFrontend::shape_text(types, false))] {
        let mut leaves = Vec::new();
        ends(&tree.expect("parses"), &mut leaves);
        for (start, end, leaf) in leaves {
            let at: String = text.chars().skip(start).take(end - start).collect();
            assert_eq!(at, leaf, "in:\n{text}");
        }
    }
}

#[test]
fn a_conditional_type_may_check_an_inferred_type() {
    for (before, after) in [("[", "]"), ("[A, ", "]"), ("[a: ", ", B]"), ("{ a: ", "; b?: C }"), ("Foo<", ">"), ("(", ")"), ("[A | ", "]")] {
        for constraint in ["string", "Map<A, 'é'>", "[A, B?]", "{ a?: 1 }"] {
            let text = |infer: &str| format!("let f: T extends {before}{infer} extends {constraint} ? 1 : 2{after} ? U : never;\nlet g = 1;");
            let parentheses = typescript(&text("(infer U)"));
            let tree = typescript(&text("infer U"));
            // The parentheses hold a whole type, so they add these nodes around it.
            let own = ["type_ ", "unionOrIntersectionOrPrimaryType ", "primaryType "];
            let bare = |lines: &[String]| lines.iter().filter(|line| !own.contains(&line.as_str())).cloned().collect::<Vec<_>>();
            let usual = bare(&parentheses).join("\n").replace("'(' (\ninferType", "inferType").replace("Identifier U\n')' )", "Identifier U");
            assert_eq!(bare(&tree).join("\n"), usual, "{}", text("infer U"));
        }
    }
    // The constraint of an `infer` that another conditional type checks against.
    let constraint = typescript("let f: T extends infer U extends string ? 1 : 2; let g: T extends [infer V extends string ? 1 : 2] ? V : 0;");
    assert_eq!(constraint.iter().filter(|line| line.starts_with("constraint")).count(), 2, "{constraint:#?}");
    assert!(TypeScriptFrontend::shape_text("let f: T extends [infer U extends string ? 1] ? U : 0;", false).is_err());
}
