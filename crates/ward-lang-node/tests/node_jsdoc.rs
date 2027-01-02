//! The JSDoc tags of top-level declarations; the test parses a tree, which the domain unit tests cannot.
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend_node::infrastructure::typescript::TypeScriptFrontend;
use ward_lang_node::domain::project::jsdoc::{Tags, declaration_tags};

fn tags_of(source: &str) -> std::collections::BTreeMap<String, Tags> {
    let unit = SourceUnit::new("a.ts", AnalysisLanguage::TypeScript, source).expect("unit");
    declaration_tags(&TypeScriptFrontend.parse(&unit).tree)
}

#[test]
fn a_block_before_a_declaration_gives_its_tags_to_the_declared_name() {
    let found = tags_of("/** @deprecated use b */\nexport function a() {}\n/** @private */\nexport const c = 1;\n");
    assert!(found["a"].has("deprecated"));
    assert_eq!(found["c"].visibility(), Some("private"));
    assert!(!found["c"].has("deprecated"));
}

#[test]
fn the_access_tag_sets_the_visibility_only_for_a_known_word() {
    let found = tags_of("/** @access package */\nexport class A {}\n/** @access secret */\nexport class B {}\n");
    assert_eq!(found["A"].visibility(), Some("package"));
    assert_eq!(found["B"].visibility(), None);
}

#[test]
fn a_plain_comment_a_nested_declaration_and_a_detached_block_give_no_tags() {
    let found = tags_of(
        "/* @deprecated */\nexport const a = 1;\nclass K {\n  /** @deprecated */\n  m() {}\n}\n/** @deprecated */\n\nfoo();\n",
    );
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn modifiers_and_enum_forms_still_name_the_declaration() {
    let found = tags_of("/** @experimental */\nexport default async function* g() {}\n/** @deprecated */\nexport declare const enum E {}\n");
    assert!(found["g"].has("experimental"));
    assert!(found["E"].has("deprecated"));
}
