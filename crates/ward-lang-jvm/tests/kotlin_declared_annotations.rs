//! The annotations written before a Kotlin class and its member functions reach the calls of other
//! files, under their full names.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, TypeFacts};
use ward_analysis_api::domain::types::{CallTarget, FactKind};
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::domain::types::KotlinTypeFacts;
use ward_lang_jvm::infrastructure::types::JdkImage;

fn parsed(path: &str, source: &str) -> (SourceUnit, SyntaxNode) {
    let unit = SourceUnit::new(path, AnalysisLanguage::Kotlin, source).expect("unit");
    let tree = KotlinFrontend.parse(&unit).tree;
    (unit, tree)
}

fn postfix_spans(node: &SyntaxNode, out: &mut Vec<Span>) {
    if node.kind == "postfixUnaryExpression" {
        out.push(node.span);
    }
    node.children.iter().for_each(|child| postfix_spans(child, out));
}

/// The target of the one call `repo.save()` of another file, `Repo` being declared by `repo`.
fn saved(repo: &str) -> CallTarget {
    let (main, tree) = parsed("src/a/Main.kt", "package a\nimport b.Repo\nclass Main {\n    fun run(repo: Repo) {\n        repo.save()\n    }\n}\n");
    let trees = BTreeMap::from([("src/a/Main.kt".to_owned(), tree.clone()), ("src/b/Repo.kt".to_owned(), parsed("src/b/Repo.kt", repo).1)]);
    let library = Arc::new(JdkImage::from_environment().expect("a JDK to read classes from"));
    let facts = KotlinTypeFacts::new(library, Arc::new(JavaFrontend)).of(trees, &BTreeMap::new());
    let mut spans = Vec::new();
    postfix_spans(&tree, &mut spans);
    let types = facts.facts_of(&main, &spans, &BTreeSet::from([FactKind::Call]));
    spans.iter().find_map(|span| types.call_target(span).cloned()).expect("the call of save")
}

/// The annotations of `save` when it is written after `written`.
fn annotations_of(imports: &str, written: &str) -> Vec<String> {
    saved(&format!("package b\n{imports}class Repo {{\n    {written} fun save(): Int = 1\n}}\n")).annotations
}

#[test]
fn a_method_keeps_the_full_names_of_its_annotations() {
    let checked = "import x.y.CheckReturnValue\n";
    for written in ["@CheckReturnValue", "@CheckReturnValue\n   ", "@CheckReturnValue(\"why\") public", "public @CheckReturnValue", "@[CheckReturnValue]"] {
        assert_eq!(annotations_of(checked, written), ["x.y.CheckReturnValue"], "{written}");
    }
    assert_eq!(annotations_of("", "@x.y.CheckReturnValue"), ["x.y.CheckReturnValue"]);
    assert_eq!(annotations_of(checked, "@CheckReturnValue<Int>"), ["x.y.CheckReturnValue"]);
    assert_eq!(annotations_of("", "@Deprecated(\"old\")"), ["kotlin.Deprecated"]);
    assert_eq!(annotations_of("", "@java.lang.Deprecated"), ["java.lang.Deprecated"]);
}

#[test]
fn an_annotation_of_something_else_or_of_no_known_name_is_not_that_of_the_method() {
    assert_eq!(annotations_of("import x.y.CheckReturnValue\n", "@get:CheckReturnValue"), Vec::<String>::new());
    assert_eq!(annotations_of("", ""), Vec::<String>::new());
    // A star import of a library that is not on the classpath gives no package.
    assert_eq!(annotations_of("import x.y.*\n", "@CheckReturnValue"), ["CheckReturnValue"]);
}

#[test]
fn a_class_keeps_its_annotations() {
    let target = saved("package b\nimport x.y.Marked\n@Marked\nclass Repo {\n    fun save(): Int = 1\n}\n");
    assert_eq!(target.declaring_annotations, ["x.y.Marked"]);
}

#[test]
fn a_hidden_declaration_is_not_the_target_of_a_call_by_its_name() {
    for level in ["level = DeprecationLevel.HIDDEN", "\"old\", level = HIDDEN"] {
        let hidden = format!("@Deprecated({level})\n    fun save(): Int = 0\n    fun save(): String = \"\"");
        let target = saved(&format!("package b\nclass Repo {{\n    {hidden}\n}}\n"));
        assert_eq!(target.annotations, Vec::<String>::new(), "{level}");
    }
    assert_eq!(annotations_of("", "@Deprecated(\"old\", level = DeprecationLevel.ERROR)"), ["kotlin.Deprecated"]);
}
