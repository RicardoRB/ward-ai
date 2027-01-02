//! `pass-nullable` over a callee that the source of another file declares: its parameters are
//! non-null where its class, its package or the method itself is `@NullMarked`.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, TypeFacts};
use ward_analysis_api::domain::types::FactKind;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::domain::checks::nullness::annotation_rules::finder;
use ward_lang_jvm::domain::types::JavaTypeFacts;
use ward_lang_jvm::infrastructure::types::JdkImage;

const HEADER: &str = "package lib;\nimport org.jspecify.annotations.NullMarked;\nimport org.jspecify.annotations.NullUnmarked;\nimport org.jspecify.annotations.Nullable;\n";

fn parsed(path: &str, source: &str) -> (SourceUnit, SyntaxNode) {
    let unit = SourceUnit::new(path, AnalysisLanguage::Java, source).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    (unit, tree)
}

fn expression_spans(node: &SyntaxNode, out: &mut Vec<Span>) {
    if node.kind == "expression" {
        out.push(node.span);
    }
    node.children.iter().for_each(|child| expression_spans(child, out));
}

/// The values reported for `source`, read beside the file `path` with the text `other`.
fn reported(path: &str, other: &str, source: &str) -> Vec<String> {
    let (main, tree) = parsed("src/shop/Main.java", source);
    let trees = BTreeMap::from([("src/shop/Main.java".to_owned(), tree.clone()), (path.to_owned(), parsed(path, other).1)]);
    let library = Arc::new(JdkImage::from_environment().expect("a JDK to read classes from"));
    let facts = JavaTypeFacts::new(library, Arc::new(KotlinFrontend)).of(trees, &BTreeMap::new());
    let mut spans = Vec::new();
    expression_spans(&tree, &mut spans);
    let types = facts.facts_of(&main, &spans, &BTreeSet::from([FactKind::Call]));
    finder("pass-nullable").expect("rule")(&tree, &types).into_iter().map(|hit| hit.value).collect()
}

/// The findings of `call` in a method, the class `lib.Lib` being declared by `lib`.
fn calling(lib: &str, call: &str) -> usize {
    let source = format!("package shop;\nimport lib.Lib;\nclass Main {{\n    void run() {{\n        {call};\n    }}\n}}\n");
    reported("src/lib/Lib.java", &format!("{HEADER}{lib}"), &source).len()
}

fn marked(member: &str) -> String {
    format!("@NullMarked\npublic class Lib {{\n    {member}\n}}\n")
}

#[test]
fn a_null_for_an_unannotated_parameter_of_a_marked_class_is_reported() {
    assert_eq!(calling(&marked("static void take(String a) {}"), "Lib.take(null)"), 1);
    assert_eq!(calling(&marked("Lib(String a) {}"), "new Lib(null)"), 1);
    assert_eq!(calling(&marked("static <T> void take(T a) {}"), "Lib.take(null)"), 1);
    assert_eq!(calling(&marked("static <T extends Object> void take(T a) {}"), "Lib.take(null)"), 1);
    assert_eq!(calling(&marked("static void take(java.util.List<@Nullable String> a) {}"), "Lib.take(null)"), 1);
    assert_eq!(calling("public class Lib {\n    @NullMarked static void take(String a) {}\n}\n", "Lib.take(null)"), 1);
}

#[test]
fn a_parameter_that_may_be_null_takes_a_null() {
    for member in [
        "static void take(@Nullable String a) {}",
        "static void take(final @Nullable String a) {}",
        "static void take(java.lang.@Nullable String a) {}",
        "static void take(@Nullable String[] a) {}",
        "static void take(String @Nullable [] a) {}",
        "@NullUnmarked static void take(String a) {}",
        "static <T extends @Nullable Object> void take(T a) {}",
        "static <T extends @Nullable Object, U extends T> void take(U a) {}",
    ] {
        assert_eq!(calling(&marked(member), "Lib.take(null)"), 0, "{member}");
    }
    assert_eq!(calling("public class Lib {\n    static void take(String a) {}\n}\n", "Lib.take(null)"), 0);
}

#[test]
fn a_type_variable_of_the_class_admits_null_by_its_bound() {
    let lib = |bound: &str| format!("@NullMarked\npublic class Lib<T{bound}> {{\n    public Lib(T a) {{}}\n    public void put(T a) {{}}\n}}\n");
    for call in ["new Lib<String>(null)", "Lib<String> lib = new Lib<>(\"a\"); lib.put(null)"] {
        assert_eq!(calling(&lib(" extends @Nullable Object"), call), 0, "{call}");
    }
    assert_eq!(calling(&lib(""), "Lib<String> lib = new Lib<>(\"a\"); lib.put(null)"), 1);
}

#[test]
fn a_nested_class_takes_the_nearest_marker_around_it() {
    let lib = |outer: &str, inner: &str| format!("{outer}\npublic class Lib {{\n    {inner} public static class In {{\n        public static void take(String a) {{}}\n    }}\n}}\n");
    let source = "package shop;\nimport lib.Lib;\nclass Main {\n    void run() {\n        Lib.In.take(null);\n    }\n}\n";
    let count = |other: String| reported("src/lib/Lib.java", &format!("{HEADER}{other}"), source).len();
    assert_eq!(count(lib("@NullMarked", "")), 1);
    assert_eq!(count(lib("@NullUnmarked", "")), 0);
    assert_eq!(count(lib("@NullMarked", "@NullUnmarked")), 0);
    assert_eq!(count(lib("@NullUnmarked", "@NullMarked")), 1);
}

#[test]
fn a_nullable_of_a_star_import_is_read_by_its_simple_name() {
    let other = "package lib;\nimport javax.annotation.*;\n@org.jspecify.annotations.NullMarked\npublic class Lib {\n    static void take(@Nullable String a) {}\n}\n";
    let source = "package shop;\nimport lib.Lib;\nclass Main {\n    void run() {\n        Lib.take(null);\n    }\n}\n";
    assert!(reported("src/lib/Lib.java", other, source).is_empty());
}

#[test]
fn a_marker_on_a_method_of_the_same_file_and_a_nullable_bound_are_read_there_too() {
    let same = |class: &str, member: &str| {
        let source = format!("{HEADER}{class}class Main {{\n    {member}\n    void run() {{\n        take(null);\n    }}\n}}\n");
        reported("src/lib/Other.java", "package lib;\nclass Other {}\n", &source).len()
    };
    assert_eq!(same("@NullMarked ", "void take(String a) {}"), 1);
    assert_eq!(same("@NullMarked ", "@NullUnmarked void take(String a) {}"), 0);
    assert_eq!(same("", "@NullMarked void take(String a) {}"), 1);
    assert_eq!(same("@NullMarked ", "<T extends @Nullable Object> void take(T a) {}"), 0);
}

#[test]
fn a_value_that_an_emptiness_test_guards_is_not_passed_as_null() {
    let run = |guard: &str| {
        let source = format!("package shop;\nimport lib.Lib;\nclass Main {{\n    void run(@javax.annotation.Nullable String uri) {{\n        {guard}Lib.take(uri);\n    }}\n}}\n");
        reported("src/lib/Lib.java", &format!("{HEADER}{}", marked("static void take(String a) {}")), &source).len()
    };
    assert_eq!(run(""), 1);
    for guard in ["if (!StringUtil.isBlank(uri)) ", "if (!StringUtil.isEmpty(uri)) ", "if (!StringUtils.isBlank(uri)) "] {
        assert_eq!(run(guard), 0, "{guard}");
    }
}
