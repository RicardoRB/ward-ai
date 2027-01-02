//! Three rules that decide from the file alone, run with no type facts, and the same rules over the
//! facts of a project of several files.

use ward_lang_jvm::domain::checks::equality::hash_code_pairs;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, TypeFacts};
use ward_analysis_api::domain::types::{CallTarget, SpanFacts, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::visits;
use ward_analysis_engine::domain::rule::FactNeed;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::domain::checks::finder_checks::TypedFind;
use ward_lang_jvm::domain::checks::imports::nested_static_import;
use ward_lang_jvm::domain::checks::nullness::optional_map;
use ward_lang_jvm::domain::checks::inheritance::useless_override;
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

/// The lines found with the facts of `text` in a project that also holds the Kotlin file `kotlin`.
fn in_mixed_project(find: &TypedFind, need: &FactNeed, text: &str, kotlin: &str) -> Vec<usize> {
    let (tree, unit) = parse("src/app/App.java", text);
    let other = SourceUnit::new("src/app/Mailer.kt", AnalysisLanguage::Kotlin, kotlin).expect("unit");
    let others = BTreeMap::from([(other.path().to_owned(), KotlinFrontend.parse(&other).tree)]);
    let library = Arc::new(JdkImage::from_environment().expect("a JDK to read classes from"));
    let trees = BTreeMap::from([(unit.path().to_owned(), tree.clone())]);
    let project = JavaTypeFacts::new(library, Arc::new(KotlinFrontend)).of(trees, &others);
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

/// What an override of a method is worth: the inherited class, the class that overrides, and
/// whether its one method, on the second line of the latter, is reported.
struct Override {
    base: &'static str,
    child: &'static str,
    useless: bool,
}

const fn case(base: &'static str, child: &'static str, useless: bool) -> Override {
    Override { base, child, useless }
}

const SAME_SIGNATURE: [Override; 7] = [
    case("class Base {\n  public void a(String s) {}\n}\n", "class Child extends Base {\n  public void a(String s) { super.a(s); }\n}\n", true),
    case("class Base<T extends Number> {\n  public T a(T t) { return t; }\n}\n", "class Child<T extends Number> extends Base<T> {\n  public T a(T t) { return super.a(t); }\n}\n", true),
    case("class Base {\n  public synchronized void a() {}\n}\n", "class Child extends Base {\n  public void a() { super.a(); }\n}\n", true),
    case("class Base {\n  public <A> A a(A first) { return first; }\n}\n", "class Child extends Base {\n  public <B> B a(B first) { return super.a(first); }\n}\n", true),
    case("class Base {\n  public void a(String... s) {}\n}\n", "class Child extends Base {\n  public void a(String... s) { super.a(s); }\n}\n", true),
    case("class Base<T> {\n  public java.util.List<T> a() { return null; }\n}\n", "class Child extends Base<String> {\n  public java.util.List<String> a() { return super.a(); }\n}\n", true),
    case("class Base<T extends Number> {\n  public <U extends T> U a(U u) { return u; }\n}\n", "class Child<T extends Number> extends Base<T> {\n  public <U extends T> U a(U u) { return super.a(u); }\n}\n", true),
];

const OTHER_SIGNATURE: [Override; 10] = [
    case("class Base<T> {\n  public <X> X[] a(X[] x) { return x; }\n}\n", "class Child<T extends Number> extends Base<T> {\n  public T[] a(T[] x) { return super.a(x); }\n}\n", false),
    case("class Base<T> {\n  public <U extends T> U a(Class<U> t) { return null; }\n}\n", "class Child<T extends Number> extends Base<T> {\n  public <U extends T> U a(Class<U> t) { return super.a(t); }\n}\n", false),
    case("class Base<T> {\n  public T a(T t) { return t; }\n}\n", "class Child<T extends Number> extends Base<T> {\n  public T a(T t) { return super.a(t); }\n}\n", false),
    case("class Base<T> {\n  public T a(T t) { return t; }\n}\n", "class Child extends Base<String> {\n  public String a(String t) { return super.a(t); }\n}\n", false),
    case("class Base {\n  public void a(String[] s) {}\n}\n", "class Child extends Base {\n  public void a(String... s) { super.a(s); }\n}\n", false),
    case("class Base {\n  public void a(String... s) {}\n}\n", "class Child extends Base {\n  public void a(String[] s) { super.a(s); }\n}\n", false),
    case("class Base {\n  public java.util.List a() { return null; }\n}\n", "class Child extends Base {\n  public java.util.List<String> a() { return super.a(); }\n}\n", false),
    case("class Base {\n  public void a(java.util.List<String> l) {}\n}\n", "class Child extends Base {\n  public void a(java.util.List l) { super.a(l); }\n}\n", false),
    case("class Base {\n  public <A> A a(A x) { return x; }\n}\n", "class Child extends Base {\n  public <A extends Number> A a(A x) { return super.a(x); }\n}\n", false),
    case("class Base {\n  public void a() {}\n}\n", "class Child extends Base {\n  public <@Deprecated A> void a() { super.a(); }\n}\n", false),
];

/// The lines found when the inherited class is in the file of the override and no fact is known.
fn in_one_file(find: &TypedFind, each: &Override) -> Vec<usize> {
    alone(find, &format!("{}{}", each.child, each.base))
}

/// The lines found when the inherited class is in another file of the project.
fn across_files(find: &TypedFind, need: &FactNeed, each: &Override) -> Vec<usize> {
    let child = format!("package app;\n{}", each.child);
    let base = format!("package app;\n{}", each.base);
    in_project(find, need, &child, &[("src/app/Base.java", &base)])
}

#[test]
fn an_override_is_useless_only_with_the_signature_it_inherits() {
    let find = useless_override::delegating_override();
    let need = useless_override::need();
    for each in SAME_SIGNATURE.iter().chain(&OTHER_SIGNATURE) {
        let line = |first: usize| if each.useless { vec![first] } else { Vec::new() };
        assert_eq!(in_one_file(&find, each), line(2), "{}", each.child);
        assert_eq!(across_files(&find, &need, each), line(3), "across files: {}", each.child);
    }
}

#[test]
fn a_raw_library_method_overridden_with_an_unread_argument_is_not_reported() {
    let find = useless_override::delegating_override();
    let need = useless_override::need();
    let child = |argument: &str| {
        format!("package app;\nclass Child extends java.beans.beancontext.BeanContextSupport {{\n  public boolean containsAll(java.util.Collection{argument} c) {{ return super.containsAll(c); }}\n}}\n")
    };
    assert!(in_project(&find, &need, &child("<Missing>"), &[]).is_empty());
}

#[test]
fn an_override_of_a_kotlin_method_with_parameters_is_not_reported() {
    let find = useless_override::delegating_override();
    let need = useless_override::need();
    let found = |kotlin: &str, method: &str| {
        let text = format!("package app;\nclass Child extends Mailer {{\n  {method}\n}}\n");
        let base = format!("package app\nopen class Mailer {{\n  {kotlin}\n}}\n");
        in_mixed_project(&find, &need, &text, &base)
    };
    for written in ["String", "String[]", "String..."] {
        let method = format!("public void send({written} recipients) {{ super.send(recipients); }}");
        assert!(found("open fun send(vararg s: String) {}", &method).is_empty(), "{written}");
    }
    // The class entry does not say whether a Kotlin parameter is a `vararg`, so even one that
    // is not stays unknown.
    let array = "public void send(String[] recipients) { super.send(recipients); }";
    assert!(found("open fun send(recipients: Array<String>) {}", array).is_empty());
    assert_eq!(found("open fun flush() {}", "public void flush() { super.flush(); }"), [3]);
}

#[test]
fn a_method_type_parameter_hides_the_class_one_of_the_same_name() {
    let find = useless_override::delegating_override();
    let need = useless_override::need();
    let hidden = case("class Base<T> {\n  public <T extends Number> T a(T t) { return t; }\n}\n", "class Child extends Base<String> {\n  public <T extends Number> T a(T t) { return super.a(t); }\n}\n", true);
    assert_eq!(in_one_file(&find, &hidden), [2]);
    // The overridden method is not listed across files: its class argument replaces the method's `T`.
    assert!(across_files(&find, &need, &hidden).is_empty());
}

#[test]
fn an_override_of_what_cannot_be_told_is_not_reported() {
    let find = useless_override::delegating_override();
    let need = useless_override::need();
    let bound = case("class Base<T extends Missing> {\n  public T a(T t) { return t; }\n}\n", "class Child<T extends Missing> extends Base<T> {\n  public T a(T t) { return super.a(t); }\n}\n", false);
    assert!(across_files(&find, &need, &bound).is_empty());
    let arguments = case("class Base {\n  public void a(java.util.List<Missing> l) {}\n}\n", "class Child extends Base {\n  public void a(java.util.List l) { super.a(l); }\n}\n", false);
    assert!(across_files(&find, &need, &arguments).is_empty());
    for access in ["", "public "] {
        let unknown = format!("class Child extends Missing {{\n  {access}void a() {{ super.a(); }}\n}}\n");
        assert!(alone(&find, &unknown).is_empty());
        assert!(in_project(&find, &need, &format!("package app;\n{unknown}"), &[]).is_empty());
    }
}

#[test]
fn a_generic_method_of_the_jdk_is_overridden_only_with_its_type_parameter() {
    let find = useless_override::delegating_override();
    let need = useless_override::need();
    let own = "package app;\nclass Child<E> extends java.util.ArrayList<E> {\n  public <X> X[] toArray(X[] a) { return super.toArray(a); }\n}\n";
    assert_eq!(in_project(&find, &need, own, &[]), [3]);
    let fixed = "package app;\nclass Child<E extends Number> extends java.util.ArrayList<E> {\n  public E[] toArray(E[] a) { return super.toArray(a); }\n}\n";
    assert!(in_project(&find, &need, fixed, &[]).is_empty());
}

/// Whether `equals-hash-code` reports a class of `text`.
fn breaks_the_pair(text: &str) -> bool {
    let (tree, unit) = parse("App.java", text);
    !hash_code_pairs::equals_hash_code(BTreeSet::new(), false)(&tree, &unit).is_empty()
}

const EQUALS: &str = "public boolean equals(Object o) { return super.equals(o); }";
const HASH_CODE: &str = "public int hashCode() { return super.hashCode(); }";

/// The lines found in the members of a class, the first on line 3, over a base class of the file
/// that declares both methods and over `Object`.
fn pair_lines(members: &[&str]) -> [Vec<usize>; 2] {
    let find = useless_override::delegating_override();
    let need = useless_override::need();
    let members = members.join("\n  ");
    let base = "class Base {\n  public boolean equals(Object o) { return o == this; }\n  public int hashCode() { return 1; }\n}\n";
    let in_file = alone(&find, &format!("\nclass Child extends Base {{\n  {members}\n}}\n{base}"));
    let object = in_project(&find, &need, &format!("package app;\nclass Child {{\n  {members}\n}}\n"), &[]);
    [in_file, object]
}

#[test]
fn a_delegating_half_of_the_pair_stays_beside_the_other_one() {
    let real_equals = "public boolean equals(Object o) { return o instanceof Child; }";
    let real_hash = "public int hashCode() { return 31; }";
    let qualified = "public boolean equals(java.lang.Object o) { return this == o; }";
    let kept = "public final boolean equals(Object o) { return super.equals(o); }";
    let locked = "public synchronized int hashCode() { return super.hashCode(); }";
    let annotated = "@Deprecated public boolean equals(Object o) { return super.equals(o); }";
    for members in [[real_equals, HASH_CODE], [EQUALS, real_hash], [qualified, HASH_CODE], [kept, HASH_CODE], [EQUALS, locked], [annotated, HASH_CODE]] {
        assert_eq!(pair_lines(&members), [vec![0_usize; 0], Vec::new()], "{members:?}");
        assert!(!breaks_the_pair(&format!("class Child {{\n  {}\n}}\n", members.join("\n  "))), "{members:?}");
    }
    let abstract_equals = "public abstract boolean equals(Object o);";
    assert_eq!(pair_lines(&[abstract_equals, HASH_CODE]), [vec![0_usize; 0], Vec::new()]);
    assert!(!breaks_the_pair(&format!("abstract class Child {{\n  {abstract_equals}\n  {HASH_CODE}\n}}\n")));
}

#[test]
fn a_delegating_method_with_no_half_that_stays_is_reported() {
    assert_eq!(pair_lines(&[EQUALS, HASH_CODE]), [vec![3, 4], vec![3, 4]]);
    assert_eq!(pair_lines(&[HASH_CODE]), [vec![3], vec![3]]);
    let overload = "public boolean equals(Label other) { return true; }";
    assert_eq!(pair_lines(&[HASH_CODE, overload]), [vec![3], vec![3]]);
    let nested = "static class Inner { public boolean equals(Object o) { return true; } }";
    assert_eq!(pair_lines(&[HASH_CODE, nested]), [vec![3], vec![3]]);
    let find = useless_override::delegating_override();
    let outer = "class Outer {\n  public boolean equals(Object o) { return true; }\n  static class Inner {\n    public int hashCode() { return super.hashCode(); }\n  }\n}\n";
    assert_eq!(in_project(&find, &useless_override::need(), &format!("package app;\n{outer}"), &[]), [5]);
}
