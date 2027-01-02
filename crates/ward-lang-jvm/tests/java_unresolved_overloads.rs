//! A call that may reach a method whose signature did not resolve, such as one that takes a class
//! of an absent library, is told nothing of the parameters of the overload that was typed instead.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, TypeFacts};
use ward_analysis_api::domain::types::FactKind;
use ward_analysis_engine::domain::check::RuleCheck;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::domain::checks::nullness::null_flow::{NullDataflowCheck, Pattern};
use ward_lang_jvm::domain::checks::nullness::annotation_rules::finder;
use ward_lang_jvm::domain::checks::expressions::operands::{CallCriteria, call_arguments_check};
use ward_lang_jvm::domain::types::JavaTypeFacts;
use ward_lang_jvm::infrastructure::types::JdkImage;

const MAIN: &str = "src/shop/Main.java";
const HEADER: &str = "package lib;\nimport javax.annotation.CheckForNull;\nimport javax.annotation.Nonnull;\nimport org.jspecify.annotations.NullMarked;\n";

/// The findings of `np-nonnull-param-violation`, `null-argument-for-non-null-parameter` and
/// `pass-nullable`, in that order.
const ALL: [usize; 3] = [1, 1, 1];
const NONE: [usize; 3] = [0, 0, 0];
/// A constructor, which `null-argument-for-non-null-parameter` does not read.
const CREATION: [usize; 3] = [1, 0, 1];

fn parsed(path: &str, source: &str) -> (SourceUnit, SyntaxNode) {
    let kotlin = path.ends_with(".kt");
    let language = if kotlin { AnalysisLanguage::Kotlin } else { AnalysisLanguage::Java };
    let unit = SourceUnit::new(path, language, source).expect("unit");
    let parse = if kotlin { KotlinFrontend.parse(&unit) } else { JavaFrontend.parse(&unit) };
    (unit, parse.tree)
}

fn expression_spans(node: &SyntaxNode, out: &mut Vec<Span>) {
    if node.kind == "expression" {
        out.push(node.span);
    }
    node.children.iter().for_each(|child| expression_spans(child, out));
}

/// The findings in `main`, read beside the files `others`.
fn reported(main: &str, others: &[(&str, String)]) -> [usize; 3] {
    let (unit, tree) = parsed(MAIN, main);
    let (kotlin, java): (BTreeMap<String, SyntaxNode>, BTreeMap<String, SyntaxNode>) = others
        .iter()
        .map(|(path, source)| ((*path).to_owned(), parsed(path, source).1))
        .partition(|(path, _)| path.ends_with(".kt"));
    let mut trees = java;
    trees.insert(MAIN.to_owned(), tree.clone());
    let library = Arc::new(JdkImage::from_environment().expect("a JDK to read classes from"));
    let facts = JavaTypeFacts::new(library, Arc::new(KotlinFrontend)).of(trees, &kotlin);
    let mut spans = Vec::new();
    expression_spans(&tree, &mut spans);
    let types = facts.facts_of(&unit, &spans, &BTreeSet::from([FactKind::Call]));
    let flow = NullDataflowCheck::new(Pattern::NonnullParamViolation, "message".to_owned());
    let arguments = call_arguments_check(CallCriteria {
        declaring_types: BTreeSet::new(),
        names: BTreeSet::new(),
        argument_types: BTreeSet::new(),
        odd_arguments: false,
        null_varargs: false,
        null_to_non_null: true,
        vararg_element_types: BTreeSet::new(),
    });
    [
        flow.matches_typed(&tree, &unit, &types).len(),
        arguments(&tree, &types).len(),
        finder("pass-nullable").expect("rule")(&tree, &types).len(),
    ]
}

/// The class `lib.<name>`, marked, with these members.
fn class(name: &str, heading: &str, members: &str) -> (&'static str, String) {
    let path = match name {
        "Box" => "src/lib/Box.java",
        "Base" => "src/lib/Base.java",
        _ => "src/lib/Other.java",
    };
    (path, format!("{HEADER}@NullMarked\npublic class {name} {heading} {{\n    {members}\n}}\n"))
}

/// The findings of `statement` in a method of `shop.Main`.
fn calling(statement: &str, others: &[(&str, String)]) -> [usize; 3] {
    let main = format!("package shop;\nimport lib.*;\nclass Main {{\n    void run() {{\n        {statement};\n    }}\n}}\n");
    reported(&main, others)
}

const STRICT: &str = "public Box(@Nonnull Box base, @Nonnull String name) {}";
const STRICT_PUT: &str = "public static void put(@Nonnull Box base, @Nonnull String name) {}";
// `Missing` is a class of an absent library; one that extends `Box` would take `null` first.
const LOOSE: &str = "public Box(@CheckForNull Missing channel, @Nonnull String name) {}";
const LOOSE_PUT: &str = "public static void put(@CheckForNull Missing channel, @Nonnull String name) {}";

#[test]
fn a_constructor_beside_one_with_an_unknown_type_is_told_nothing() {
    let call = |members: String| calling("new Box(null, \"x\")", &[class("Box", "", &members)]);
    assert_eq!(call(format!("{LOOSE}\n    {STRICT}")), NONE);
    assert_eq!(call(STRICT.to_owned()), CREATION);
    assert_eq!(call(format!("public Box(Missing a, int b, int c) {{}}\n    {STRICT}")), CREATION);
    assert_eq!(call(format!("public static void put(Missing a, int b) {{}}\n    {STRICT}")), CREATION);
}

#[test]
fn a_method_beside_one_with_an_unknown_type_is_told_nothing() {
    let call = |members: String| calling("Box.put(null, \"x\")", &[class("Box", "", &members)]);
    assert_eq!(call(format!("{LOOSE_PUT}\n    {STRICT_PUT}")), NONE);
    assert_eq!(call(STRICT_PUT.to_owned()), ALL);
    assert_eq!(call(format!("public static void take(Missing a, int b) {{}}\n    {STRICT_PUT}")), ALL);
    assert_eq!(call(format!("public static void put(Missing a) {{}}\n    {STRICT_PUT}")), ALL);
    // The type of the result does not resolve.
    assert_eq!(call(format!("public static Missing put(Integer a, String b) {{ return null; }}\n    {STRICT_PUT}")), NONE);
}

#[test]
fn an_unknown_type_in_an_inherited_or_an_inheriting_class_withholds_too() {
    let call = |base: &str, sub: &str| calling("Box.put(null, \"x\")", &[class("Base", "", base), class("Box", "extends Base", sub)]);
    assert_eq!(call(LOOSE_PUT, STRICT_PUT), NONE);
    assert_eq!(call(STRICT_PUT, LOOSE_PUT), NONE);
    assert_eq!(call("", STRICT_PUT), ALL);
    assert_eq!(call(STRICT_PUT, ""), ALL);
    assert_eq!(call("public static void take(Missing a, String b) {}", STRICT_PUT), ALL);
}

#[test]
fn a_variable_arity_method_with_an_unknown_type_takes_more_arguments() {
    let strict = "public static void put(@Nonnull Box base, String a, String b) {}";
    let call = |other: &str| calling("Box.put(null, \"x\", \"y\")", &[class("Box", "", &format!("{other}\n    {strict}"))]);
    assert_eq!(call("public static void put(@CheckForNull Missing first, Object... rest) {}"), NONE);
    assert_eq!(call("public static void put(Missing a, Object b, Object c, Object d, Object... rest) {}"), ALL);
    assert_eq!(call(""), ALL);
}

#[test]
fn a_call_of_this_or_super_is_told_nothing() {
    let parent = |loose: &str| class("Box", "", &format!("{loose}\n    {STRICT}"));
    let child = "package shop;\nimport lib.*;\nclass Main extends Box {\n    Main() {\n        super(null, \"x\");\n    }\n}\n";
    assert_eq!(reported(child, &[parent(LOOSE)]), NONE);
    assert_eq!(reported(child, &[parent("")]), ALL);
    let own = |loose: &str| {
        let main = format!("package shop;\nimport javax.annotation.*;\n@org.jspecify.annotations.NullMarked\nclass Main {{\n    {loose}\n    Main(@Nonnull Main base, @Nonnull String name) {{}}\n    Main() {{\n        this(null, \"x\");\n    }}\n}}\n");
        reported(&main, &[])
    };
    assert_eq!(own("Main(@CheckForNull Missing channel, @Nonnull String name) {}"), NONE);
    assert_eq!(own(""), ALL);
}

#[test]
fn a_nearer_class_that_has_only_an_unknown_signature_withholds_the_outer_method() {
    let nested = |inner: &str| {
        let main = format!("package shop;\nimport javax.annotation.*;\n@org.jspecify.annotations.NullMarked\nclass Main {{\n    static void put(@Nonnull Main base, @Nonnull String name) {{}}\n    static class In {{\n        {inner}\n        void run() {{\n            put(null, \"x\");\n        }}\n    }}\n}}\n");
        reported(&main, &[])
    };
    assert_eq!(nested("void put(@CheckForNull Missing channel, String name) {}"), NONE);
    assert_eq!(nested("void take(@CheckForNull Missing channel, String name) {}"), ALL);
    assert_eq!(nested(""), ALL);
}

#[test]
fn a_statically_imported_name_is_read_from_every_owner() {
    let call = |other: &str| {
        let main = "package shop;\nimport static lib.Box.put;\nimport static lib.Other.put;\nclass Main {\n    void run() {\n        put(null, \"x\");\n    }\n}\n";
        reported(main, &[class("Box", "", STRICT_PUT), class("Other", "", other)])
    };
    assert_eq!(call(LOOSE_PUT), NONE);
    assert_eq!(call(""), ALL);
}

#[test]
fn a_function_of_a_kotlin_class_with_an_unknown_type_withholds_the_java_one() {
    let base = || class("Base", "", "public void put(@Nonnull Box base, @Nonnull String name) {}");
    let call = |functions: &str| {
        let tool = format!("package lib\n\nclass Tool : Base() {{\n    {functions}\n}}\n");
        calling("Tool tool = new Tool(); tool.put(null, \"x\")", &[base(), class("Box", "", ""), ("src/lib/Tool.kt", tool)])
    };
    assert_eq!(call(""), ALL);
    assert_eq!(call("fun put(channel: Missing?, name: String) {}"), NONE);
    assert_eq!(call("fun put(channel: Missing?, name: String, extra: Int = 0) {}"), NONE);
    assert_eq!(call("fun put(vararg channels: Missing) {}"), NONE);
    assert_eq!(call("fun put(a: String, b: String) = a"), NONE);
    assert_eq!(call("fun put(channel: Missing?, name: String, extra: Int) {}"), ALL);
    assert_eq!(call("fun take(channel: Missing?, name: String) {}"), ALL);
    assert_eq!(call("@Deprecated(\"old\", level = DeprecationLevel.HIDDEN)\n    fun put(channel: Missing?, name: String) {}"), ALL);
}

#[test]
fn a_cast_null_of_a_known_type_chooses_its_overload() {
    let members = format!("public Box(@CheckForNull Integer id, @Nonnull String name) {{}}\n    {STRICT}");
    let call = |first: &str| calling(&format!("new Box({first}, \"x\")"), &[class("Box", "", &members)]);
    assert_eq!(call("(Integer) null"), NONE);
    assert_eq!(call("(Box) null"), [1, 0, 0]);
}

#[test]
fn an_argument_of_unknown_type_among_overloads_that_differ_withholds() {
    let call = |first: &str, members: &str| calling(&format!("Box.put({first}, null)"), &[class("Box", "", members), class("Base", "extends Box", "")]);
    let differ = "public static void put(Box a, @Nonnull String b) {}\n    public static void put(Base a, @CheckForNull String b) {}";
    let reversed = "public static void put(Box a, @CheckForNull String b) {}\n    public static void put(Base a, @Nonnull String b) {}";
    let agree = "public static void put(Box a, @Nonnull String b) {}\n    public static void put(Base a, @Nonnull String b) {}";
    assert_eq!(call("Missing.value()", differ), NONE);
    assert_eq!(call("Missing.value()", reversed), NONE);
    assert_eq!(call("Missing.value()", agree), ALL);
    // A known type, and `null` itself, choose as before.
    assert_eq!(call("new Box()", differ), ALL);
    assert_eq!(call("null", reversed), [1, 1, 2]);
}

#[test]
fn a_method_of_the_same_file_is_not_read_for_a_call_that_may_reach_an_inherited_one() {
    let same_file = |base: &str| {
        let main = "package shop;\nimport lib.*;\nimport javax.annotation.*;\n@org.jspecify.annotations.NullMarked\nclass Main extends Base {\n    static void put(@Nonnull Box box, String name) {}\n    void run() {\n        put(null, \"x\");\n    }\n}\n";
        reported(main, &[class("Base", "", base), class("Box", "", "")])
    };
    assert_eq!(same_file("public static void put(@CheckForNull Missing channel, String name) {}"), NONE);
    assert_eq!(same_file(""), ALL);
}
