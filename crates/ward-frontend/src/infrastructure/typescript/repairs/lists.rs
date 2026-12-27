//! The lists of repairs of each grammar. The order matters only at one token: the narrow ones come
//! first, and the statement-fragment repair, which would break the methods of a class, last.

use super::view::View;
use super::{additions, jsx, lines, loose_names, modules, names, separators, templates, types};
use crate::infrastructure::repair::{Lists, Repair};

/// What tree-sitter-typescript reads wrongly without an error.
const TYPESCRIPT_REWRITES: [Repair<View>; 2] = [
    Repair { name: "template-type-arguments", example: "let a = tag<T>`x`;", edits: templates::template_type_arguments },
    Repair { name: "joined-default-export", example: "export\ndefault a;", edits: modules::joined_default_export },
];

/// What tree-sitter-typescript rejects.
const TYPESCRIPT_REPAIRS: [Repair<View>; 29] = [
    Repair { name: "variance-modifier", example: "interface Box<in out T> { a: T }", edits: types::variance_modifiers },
    Repair { name: "export-type-star", example: "export type * from 'm';", edits: types::export_type_star },
    Repair { name: "typeof-import", example: "const loaded = await load<typeof import('m')>();", edits: types::type_query_import },
    Repair { name: "generic-import-type", example: "type Loaded = import('m').Shape<string>;", edits: types::generic_import_type },
    Repair { name: "template-escape", example: "let path = String.raw`C:\\users`;", edits: templates::template_escapes },
    Repair { name: "import-type-alias", example: "import type short = b.c;", edits: types::import_type_alias },
    Repair { name: "unnamed-abstract-class", example: "export default abstract class { a = 1; }", edits: types::unnamed_abstract_class },
    Repair { name: "bigint-comparison", example: "let less = a as bigint < b;", edits: types::bigint_comparison },
    Repair { name: "static-index-signature", example: "class Keyed { static [key: string]: number; }", edits: types::static_index },
    Repair { name: "tuple-label-name", example: "type Pair = [string: A, number?: B];", edits: names::tuple_label_name },
    Repair { name: "compared-name", example: "if (n < never.length) { a(); }", edits: names::compared_name },
    Repair { name: "member-keyword-name", example: "class A { abstract(): void {} }", edits: names::member_keyword_name },
    Repair { name: "member-operator-name", example: "interface A {\n  a(): B\n  in(): C\n}", edits: names::member_operator_name },
    Repair { name: "using-name", example: "let using = 1; using = 2;", edits: names::using_name },
    Repair { name: "listed-type-name", example: "export { type, a } from 'm';", edits: names::listed_type_name },
    Repair { name: "operator-as-name", example: "let as = 1;", edits: names::operator_as_name },
    Repair { name: "type-only-as-name", example: "import { type as } from 'm';", edits: names::type_only_as_name },
    Repair { name: "type-only-from-name", example: "import type from from 'm';", edits: names::type_only_from_name },
    Repair { name: "abstract-statement-name", example: "abstract = 1;", edits: names::abstract_statement_name },
    Repair { name: "listed-keyword-name", example: "import { typeof as a } from 'm';", edits: names::listed_keyword_name },
    Repair { name: "import-attributes", example: "export { a } from \"m\" with { type: \"json\" };", edits: modules::import_attributes },
    Repair { name: "import-phase", example: "import defer * as ns from \"m\";", edits: modules::import_phase },
    Repair { name: "non-ascii-blank", example: "a = 1\u{a0}\nb = 2;", edits: lines::plain_blanks },
    Repair { name: "line-semicolon", example: "declare const minus: 1\n-1;", edits: lines::line_semicolon },
    Repair { name: "signature-semicolon", example: "interface Calls {\n  a: B\n  <T>(a: T): T\n}", edits: lines::signature_semicolon },
    Repair { name: "default-export-semicolon", example: "export default function () {} function after() {}", edits: additions::default_export_semicolon },
    Repair { name: "for-call-target", example: "for (f() in a);", edits: additions::call_target_member },
    Repair { name: "checked-infer", example: "type Inner<T> = T extends [infer U extends string ? 1 : 2] ? U : 0;", edits: additions::checked_infer },
    Repair { name: "call-before-block", example: "call (a) {\n}", edits: lines::call_before_block },
];

/// What tree-sitter-typescript rejects in a `.tsx` file.
const TSX_REPAIRS: [Repair<View>; 30] = [
    Repair { name: "variance-modifier", example: "interface Box<in out T> { a: T }", edits: types::variance_modifiers },
    Repair { name: "export-type-star", example: "export type * from 'm';", edits: types::export_type_star },
    Repair { name: "typeof-import", example: "const loaded = await load<typeof import('m')>();", edits: types::type_query_import },
    Repair { name: "generic-import-type", example: "type Loaded = import('m').Shape<string>;", edits: types::generic_import_type },
    Repair { name: "template-escape", example: "let path = String.raw`C:\\users`;", edits: templates::template_escapes },
    Repair { name: "import-type-alias", example: "import type short = b.c;", edits: types::import_type_alias },
    Repair { name: "unnamed-abstract-class", example: "export default abstract class { a = 1; }", edits: types::unnamed_abstract_class },
    Repair { name: "bigint-comparison", example: "let less = a as bigint < b;", edits: types::bigint_comparison },
    Repair { name: "static-index-signature", example: "class Keyed { static [key: string]: number; }", edits: types::static_index },
    Repair { name: "tuple-label-name", example: "type Pair = [string: A, number?: B];", edits: names::tuple_label_name },
    Repair { name: "compared-name", example: "if (n < never.length) { a(); }", edits: names::compared_name },
    Repair { name: "member-keyword-name", example: "class A { abstract(): void {} }", edits: names::member_keyword_name },
    Repair { name: "member-operator-name", example: "interface A {\n  a(): B\n  in(): C\n}", edits: names::member_operator_name },
    Repair { name: "using-name", example: "let using = 1; using = 2;", edits: names::using_name },
    Repair { name: "listed-type-name", example: "export { type, a } from 'm';", edits: names::listed_type_name },
    Repair { name: "operator-as-name", example: "let as = 1;", edits: names::operator_as_name },
    Repair { name: "type-only-as-name", example: "import { type as } from 'm';", edits: names::type_only_as_name },
    Repair { name: "type-only-from-name", example: "import type from from 'm';", edits: names::type_only_from_name },
    Repair { name: "abstract-statement-name", example: "abstract = 1;", edits: names::abstract_statement_name },
    Repair { name: "listed-keyword-name", example: "import { typeof as a } from 'm';", edits: names::listed_keyword_name },
    Repair { name: "import-attributes", example: "export { a } from \"m\" with { type: \"json\" };", edits: modules::import_attributes },
    Repair { name: "import-phase", example: "import defer * as ns from \"m\";", edits: modules::import_phase },
    Repair { name: "non-ascii-blank", example: "a = 1\u{a0}\nb = 2;", edits: lines::plain_blanks },
    Repair { name: "line-semicolon", example: "declare const minus: 1\n-1;", edits: lines::line_semicolon },
    Repair { name: "signature-semicolon", example: "interface Calls {\n  a: B\n  <T>(a: T): T\n}", edits: lines::signature_semicolon },
    Repair { name: "default-export-semicolon", example: "export default function () {} function after() {}", edits: additions::default_export_semicolon },
    Repair { name: "for-call-target", example: "for (f() in a);", edits: additions::call_target_member },
    Repair { name: "checked-infer", example: "type Inner<T> = T extends [infer U extends string ? 1 : 2] ? U : 0;", edits: additions::checked_infer },
    Repair { name: "bare-ampersand", example: "let a = <p>&#128276;</p>;", edits: jsx::bare_ampersands },
    Repair { name: "call-before-block", example: "call (a) {\n}", edits: lines::call_before_block },
];

/// What tree-sitter-javascript rejects.
const JAVASCRIPT_REPAIRS: [Repair<View>; 29] = [
    Repair { name: "line-breaks", example: "var html = 1 <!-- b c\n;", edits: separators::line_breaks },
    Repair { name: "keyword-jsx-name", example: "let a = <p for=\"b\" />;", edits: jsx::keyword_jsx_name },
    Repair { name: "bare-ampersand", example: "let a = <p>&#128276;</p>;", edits: jsx::bare_ampersands },
    Repair { name: "raw-jsx-closer", example: "let a = <p>b -> c</p>;", edits: jsx::raw_closers },
    Repair { name: "hook-declaration", example: "hook useThing() {}", edits: jsx::hook_declaration },
    Repair { name: "modifier-line-break", example: "class A { private b; }", edits: jsx::modifier_line_break },
    Repair { name: "template-escape", example: "let path = String.raw`C:\\users`;", edits: templates::template_escapes },
    Repair { name: "yield-name", example: "function named(yield) { return yield; }", edits: loose_names::yield_name },
    Repair { name: "updated-undefined", example: "undefined += 1;", edits: loose_names::updated_undefined },
    Repair { name: "using-before-of", example: "for (using of of);", edits: loose_names::using_before_of },
    Repair { name: "of-name", example: "for (async of => {}; i < 10; ++i);", edits: loose_names::of_name },
    Repair { name: "star-alias", example: "export * as function from \"m\";", edits: loose_names::star_alias },
    Repair { name: "wrapped-target", example: "[(a)] = b;", edits: loose_names::wrapped_targets },
    Repair { name: "call-assignment", example: "f() = 1;", edits: loose_names::call_assignment },
    Repair { name: "initialized-for-in", example: "for (var a = b ? c : d in e);", edits: loose_names::initialized_for_in },
    Repair { name: "regex-equals", example: "async function f() { await /=/g; }", edits: loose_names::regex_equals },
    Repair { name: "octal-member", example: "017.toString();", edits: loose_names::octal_member },
    Repair { name: "member-operator-name", example: "class A {\n  a = b\n  in() {}\n}", edits: names::member_operator_name },
    Repair { name: "using-name", example: "let using = 1; using = 2;", edits: names::using_name },
    Repair { name: "listed-keyword-name", example: "import { class as a } from 'm';", edits: names::listed_keyword_name },
    Repair { name: "import-attributes", example: "export { a } from \"m\" assert { type: \"json\" };", edits: modules::import_attributes },
    Repair { name: "import-phase", example: "import defer * as ns from \"m\";", edits: modules::import_phase },
    Repair { name: "joined-default-export", example: "export\ndefault a;", edits: modules::joined_default_export },
    Repair { name: "non-ascii-blank", example: "a = 1\u{a0}\nb = 2;", edits: lines::plain_blanks },
    Repair { name: "line-semicolon", example: "export {}\n[1].map(f);", edits: lines::line_semicolon },
    Repair { name: "statement-end", example: "while (a) { if (b) break\n/c/.test(d) }", edits: separators::statement_end },
    Repair { name: "joined-lines", example: "let\n{ a } = b;", edits: separators::joined_lines },
    Repair { name: "default-export-semicolon", example: "export default function () {} function after() {}", edits: additions::default_export_semicolon },
    Repair { name: "for-call-target", example: "for (f() in a);", edits: additions::call_target_member },
];

pub(super) const TYPESCRIPT: Lists<'static, View> = Lists { rewrites: &TYPESCRIPT_REWRITES, repairs: &TYPESCRIPT_REPAIRS };
pub(super) const TSX: Lists<'static, View> = Lists { rewrites: &TYPESCRIPT_REWRITES, repairs: &TSX_REPAIRS };
pub(super) const JAVASCRIPT: Lists<'static, View> = Lists { rewrites: &[], repairs: &JAVASCRIPT_REPAIRS };
