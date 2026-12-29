//! Three rules that decide from the file alone, run with no type facts, and the same rules over the
//! facts of a project of several files.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, TypeFacts};
use ward_analysis_api::domain::types::{CallTarget, SpanFacts, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::visits;
use ward_analysis_engine::domain::rule::FactNeed;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::domain::checks::support::TypedFind;
use ward_lang_jvm::domain::checks::{nested_static_import, optional_map, useless_override};
use ward_lang_jvm::domain::types::JavaTypeFacts;
use ward_lang_jvm::infrastructure::types::JdkImage;

fn parse(path: &str, text: &str) -> (SyntaxNode, SourceUnit) {
    let unit = SourceUnit::new(path, AnalysisLanguage::Java, text).expect("unit");
    (JavaFrontend.parse(&unit).tree, unit)
}

fn lines(find: &TypedFind, tree: &SyntaxNode, facts: &UnitTypeFacts) -> Vec<usize> {
    find(tree, facts).iter().map(Span::start_line).collect()
}

/// The lines found with no type fact at all.
fn alone(find: &TypedFind, text: &str) -> Vec<usize> {
    let (tree, _) = parse("App.java", text);
    lines(find, &tree, &UnitTypeFacts::default())
}

/// The lines found with the facts of `text` in a project that also holds `others`.
fn in_project(find: &TypedFind, need: &FactNeed, text: &str, others: &[(&str, &str)]) -> Vec<usize> {
    let (tree, unit) = parse("src/app/App.java", text);
    let mut trees = BTreeMap::from([(unit.path().to_owned(), tree.clone())]);
    for (path, source) in others {
        trees.insert((*path).to_owned(), parse(path, source).0);
    }
    let library = Arc::new(JdkImage::from_environment().expect("a JDK to read classes from"));
    let project = JavaTypeFacts::new(library, Arc::new(KotlinFrontend)).of(trees, &BTreeMap::new());
    let kinds: BTreeSet<_> = need.facts.iter().copied().collect();
    let spans: Vec<Span> = visits(&tree, &|k| need.node_kinds.contains(k))
        .iter()
        .map(|visit| visit.node.span)
        .collect();
    lines(find, &tree, &project.facts_of(&unit, &spans, &kinds))
}

#[test]
fn the_superclass_in_the_file_decides_the_access_of_an_override() {
    let find = useless_override::delegating_override();
    let same = "class Base {\n  public void a() {}\n  protected void b() {}\n}\nclass Child extends Base {\n  public void a() { super.a(); }\n  protected void b() { super.b(); }\n}\n";
    assert_eq!(alone(&find, same), [6, 7]);
    let wider = "class Base {\n  protected void a() {}\n  void b() {}\n}\nclass Child extends Base {\n  public void a() { super.a(); }\n  protected void b() { super.b(); }\n}\n";
    assert!(alone(&find, wider).is_empty());
}

#[test]
fn a_superclass_is_followed_only_under_the_name_extends_writes() {
    let find = useless_override::delegating_override();
    let other = "class Holder {\n  static class Base {\n    public void a() {}\n  }\n}\nclass Child extends Base {\n  public void a() { super.a(); }\n}\n";
    assert!(alone(&find, other).is_empty());
    let overload = "class Base {\n  public void a(Object o) {}\n}\nclass Child extends Base {\n  public void a(String o) { super.a(o); }\n}\n";
    assert!(alone(&find, overload).is_empty());
    let generic = "class Base<T> {\n  public void a(T value) {}\n}\nclass Child<T> extends Base<T> {\n  public void a(T value) { super.a(value); }\n}\n";
    assert_eq!(alone(&find, generic), [5]);
}

#[test]
fn a_body_the_typer_gives_no_class_stays_silent_with_facts() {
    let find = useless_override::delegating_override();
    let need = useless_override::need();
    let text = "package app;\nclass App extends Thread {\n  Object anonymous = new Thread() {\n    public void run() { super.run(); }\n  };\n  enum Kind {\n    ONE {\n      public String toString() { return super.toString(); }\n    }\n  }\n  void f() {\n    class Local extends Thread {\n      public void run() { super.run(); }\n    }\n  }\n  public void interrupt() { super.interrupt(); }\n}\n";
    assert_eq!(in_project(&find, &need, text, &[]), [16]);
}

#[test]
fn a_protected_override_is_useless_only_within_the_package_of_the_inherited_method() {
    let find = useless_override::delegating_override();
    let need = useless_override::need();
    let base = "package app;\npublic class Base {\n  protected void a() {}\n}\n";
    let near = "package app;\nclass Child extends Base {\n  protected void a() { super.a(); }\n}\n";
    assert_eq!(in_project(&find, &need, near, &[("src/app/Base.java", base)]), [3]);
    let base = "package lib;\npublic class Base {\n  protected void a() {}\n}\n";
    let far = "package app;\nclass Child extends lib.Base {\n  protected void a() { super.a(); }\n}\n";
    assert!(in_project(&find, &need, far, &[("src/lib/Base.java", base)]).is_empty());
}

#[test]
fn the_owner_declared_in_the_file_decides_a_static_import() {
    let find = nested_static_import::nested_type_static_import();
    let nested = "package app;\nimport static app.Outer.Inner;\nclass Outer {\n  static class Inner {}\n}\n";
    assert_eq!(alone(&find, nested), [2]);
    let constant = "package app;\nimport static app.Outer.Inner;\nclass Outer {\n  static final int Inner = 1;\n}\n";
    assert!(alone(&find, constant).is_empty());
    let both = "package app;\nimport static app.Outer.Inner;\nclass Outer {\n  static class Inner {}\n  static void Inner() {}\n}\n";
    assert!(alone(&find, both).is_empty());
    let inherited = "package app;\nimport static app.Outer.Inner;\nclass Outer extends Unknown {\n  static class Inner {}\n}\n";
    assert!(alone(&find, inherited).is_empty());
    assert!(alone(&find, "import static java.util.Map.Entry;\n").is_empty());
}

#[test]
fn an_owner_in_another_file_of_the_project_decides_a_static_import() {
    let find = nested_static_import::nested_type_static_import();
    let need = nested_static_import::need();
    let text = "package app;\nimport static lib.Owner.Item;\nclass App {}\n";
    let in_owner = |owner: &str| in_project(&find, &need, text, &[("src/lib/Owner.java", owner)]);
    assert_eq!(in_owner("package lib;\npublic class Owner {\n  public static class Item {}\n}\n"), [2]);
    assert!(in_owner("package lib;\npublic class Owner {\n  public static final int Item = 1;\n}\n").is_empty());
    assert!(in_owner("package lib;\npublic enum Owner {\n  Item\n}\n").is_empty());
    assert!(in_owner("package lib;\npublic class Owner extends Missing {\n  public static class Item {}\n}\n").is_empty());
}

#[test]
fn the_declared_type_of_the_receiver_decides_a_mapping_to_an_optional() {
    let find = optional_map::mapped_to_optional();
    let declared = "import java.util.Optional;\nclass A {\n  Optional<String> field;\n  void f(Optional<String> name) {\n    name.map(v -> Optional.of(v));\n    field.map(v -> Optional.of(v));\n    Optional.of(\"a\").map(v -> Optional.empty());\n  }\n}\n";
    assert_eq!(alone(&find, declared), [5, 6, 7]);
    let own_class = "import java.util.Optional;\nclass A {\n  Matcher name;\n  void f() {\n    name.map(v -> Optional.of(v));\n  }\n}\nclass Matcher {\n  Object map(Object f) { return f; }\n}\n";
    assert!(alone(&find, own_class).is_empty());
    let hidden = "import java.util.Optional;\nclass A {\n  Optional<String> name;\n  void f(Box name) {\n    name.map(v -> Optional.of(v));\n  }\n  void g() {\n    var name = box();\n    name.map(v -> Optional.of(v));\n  }\n}\n";
    assert!(alone(&find, hidden).is_empty());
    let parameter_elsewhere = "import java.util.Optional;\nclass A {\n  void f() {\n    name.map(v -> Optional.of(v));\n  }\n  void g(Optional<String> name) {}\n}\n";
    assert!(alone(&find, parameter_elsewhere).is_empty());
    let component = "import java.util.Optional;\nclass A {\n  Optional<String> name;\n  record R(Box name) {\n    void f() {\n      name.map(v -> Optional.of(v));\n    }\n  }\n}\n";
    assert!(alone(&find, component).is_empty());
    let own_optional = "class A {\n  void f(Optional<String> name) {\n    name.map(v -> Optional.of(v));\n  }\n}\nclass Optional<T> {}\n";
    assert!(alone(&find, own_optional).is_empty());
}

/// The facts of one call to `method` of `class` at the last place `token` is written.
fn call_fact(text: &str, token: &str, class: &str, method: &str) -> (String, SpanFacts) {
    let start = text.rfind(token).expect("token");
    let span = Span::from_byte_range(text, start..start + token.len()).expect("span");
    let declaring_type = TypeRef { name: class.to_owned(), arguments: Vec::new(), array_depth: 0, primitive: false };
    let target = CallTarget { declaring_type: Some(declaring_type), name: method.to_owned(), ..CallTarget::default() };
    let facts = SpanFacts { call: Some(Box::new(target)), ..SpanFacts::default() };
    (UnitTypeFacts::key(&span), facts)
}

#[test]
fn the_called_method_decides_a_transform() {
    let find = optional_map::mapped_to_optional();
    let text = "import com.google.common.base.Optional;\nclass A {\n  void f() {\n    source().transform(v -> Optional.of(v));\n  }\n}\n";
    let (tree, _) = parse("App.java", text);
    let found = |class: &str| {
        let fact = call_fact(text, "source().transform(v -> Optional.of(v))", class, "transform");
        lines(&find, &tree, &UnitTypeFacts::new(BTreeMap::from([fact])))
    };
    assert_eq!(found("com.google.common.base.Optional"), [4]);
    assert!(found("org.example.Matcher").is_empty());
    assert!(found("java.util.Optional").is_empty());
}
