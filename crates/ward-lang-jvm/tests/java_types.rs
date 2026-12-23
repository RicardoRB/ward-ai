//! The native Java type facts over small projects: the scenarios of `NativeJvmTypeFactsTest`,
//! `NativeJvmTypeFactsBreadthTest`, `NativeJvmTypeFactsMembersTest` and
//! `NativeJvmTypeFactsComponentsTest`. JDK classes are read from the JDK that runs the tests.
#[path = "common/probe.rs"]
mod probe;

use probe::Probe;
use ward_lang_jvm::domain::checks::law_of_demeter::finder as law_of_demeter;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use ward_lang_jvm::infrastructure::types::{ClasspathLibrary, JdkImage};
use ward_analysis_api::domain::ir::Span;
use ward_analysis_api::domain::types::{CallTarget, ConstantValue, EqualsBody, TypeKind, TypeMembers};
use ward_lang_jvm::domain::types::JvmLibrary;
use ward_lang_jvm::infrastructure::types::jdk_for_release;

fn body(statements: &str) -> String {
    format!(
        "package app;\nimport java.util.*;\nimport java.util.function.*;\npublic class App {{\n  String name = \"n\";\n  static final int PORT = 8080;\n  int[] numbers = new int[2];\n  void run(List<String> items, Map<String, Integer> counts, Object any) {{\n{statements}\n  }}\n}}\n"
    )
}

#[test]
fn types_literals_locals_and_fields() {
    let probe = Probe::of(&body("    String a = name;\n    int b = PORT;\n    long c = numbers.length + 1L;\n    var d = \"x\" + b;\n    double e = 1.5 * b;"));

    assert_eq!(probe.type_of("name"), "java.lang.String");
    assert_eq!(probe.type_of("PORT"), "int");
    assert_eq!(probe.type_of("numbers.length"), "int");
    assert_eq!(probe.type_of("numbers.length + 1L"), "long");
    assert_eq!(probe.type_of("\"x\" + b"), "java.lang.String");
    assert_eq!(probe.type_of("1.5 * b"), "double");
}

#[test]
fn resolves_a_library_call_target() {
    let probe = Probe::of(&body("    boolean same = Objects.equals(name, any);"));

    let target = probe.call("Objects.equals(name, any)").expect("a target");
    assert_eq!(target.declaring_type.expect("type").name, "java.util.Objects");
    assert_eq!(target.name, "equals");
    let parameters: Vec<String> = target.parameters.iter().map(|p| p.name.clone()).collect();
    assert_eq!(parameters, ["java.lang.Object", "java.lang.Object"]);
    assert_eq!(target.return_type.expect("return").name, "boolean");
    assert!(target.is_static);
    assert_eq!(probe.type_of("Objects.equals(name, any)"), "boolean");
}

#[test]
fn a_call_target_declared_in_source_carries_its_parameter_names_and_a_library_one_does_not() {
    let probe = Probe::of(&body("    run(items, counts, any);\n    Objects.equals(name, any);"));

    assert_eq!(probe.call("run(items, counts, any)").expect("a target").parameter_names, ["items", "counts", "any"]);
    assert!(probe.call("Objects.equals(name, any)").expect("a target").parameter_names.is_empty(), "the JDK image keeps no names");
}

fn parameters(probe: &Probe, call: &str) -> Vec<String> {
    probe.call(call).expect("a target").parameters.iter().map(|p| p.name.clone()).collect()
}

#[test]
fn chooses_overloads_by_phase() {
    let probe = Probe::of(&body("    var a = Math.max(1, 2L);\n    var b = Math.abs(1.5f);\n    var c = String.valueOf(any);\n    var d = Arrays.asList(1, 2);\n    var e = List.of(\"a\");"));

    assert_eq!(parameters(&probe, "Math.max(1, 2L)"), ["long", "long"]);
    assert_eq!(probe.type_of("Math.abs(1.5f)"), "float");
    assert_eq!(parameters(&probe, "String.valueOf(any)"), ["java.lang.Object"]);
    assert_eq!(probe.type_of("Arrays.asList(1, 2)"), "java.util.List<java.lang.Integer>");
    assert_eq!(probe.type_of("List.of(\"a\")"), "java.util.List<java.lang.String>");
}

#[test]
fn substitutes_generics_and_infers_from_lambdas() {
    let probe = Probe::of(&body("    var a = items.get(0);\n    var b = counts.get(\"k\");\n    var c = items.stream().map(s -> s.length()).toList();\n    for (String s : items) { var l = s.length(); }\n    var d = counts.entrySet().iterator().next().getValue();"));

    assert_eq!(probe.type_of("items.get(0)"), "java.lang.String");
    assert_eq!(probe.type_of("counts.get(\"k\")"), "java.lang.Integer");
    assert_eq!(probe.type_of("items.stream().map(s -> s.length()).toList()"), "java.util.List<java.lang.Integer>");
    assert_eq!(probe.type_of("s.length()"), "int");
    assert_eq!(probe.type_of("counts.entrySet().iterator().next().getValue()"), "java.lang.Integer");
}

#[test]
fn a_var_loop_takes_the_element_type_of_an_array_an_iterable_and_a_wildcard() {
    let probe = Probe::of(&body("    List<? extends Number> numbersList = null;\n    for (var a : items) { var x = a.length(); }\n    for (var b : numbers) { var y = b + 1; }\n    for (var c : numbersList) { var z = c.intValue(); }\n    for (var d : any) { }"));

    assert_eq!(probe.type_of("a.length()"), "int");
    assert_eq!(probe.type_of("b + 1"), "int");
    assert_eq!(probe.type_of("c.intValue()"), "int");
}

#[test]
fn types_creation_casts_ternaries_and_patterns() {
    let probe = Probe::of(&body("    List<String> a = new ArrayList<>();\n    var b = new HashMap<String, Integer>();\n    String c = (String) any;\n    var d = any != null ? name : \"x\";\n    if (any instanceof String s) { var n = s.trim(); }\n    int[] e = new int[3];"));

    assert_eq!(probe.type_of("new ArrayList<>()"), "java.util.ArrayList<java.lang.String>");
    assert!(probe.call("new ArrayList<>()").is_some());
    assert_eq!(probe.type_of("new HashMap<String, Integer>()"), "java.util.HashMap<java.lang.String, java.lang.Integer>");
    assert_eq!(probe.type_of("(String) any"), "java.lang.String");
    assert_eq!(probe.type_of("any != null ? name : \"x\""), "java.lang.String");
    assert_eq!(probe.type_of("s.trim()"), "java.lang.String");
    assert_eq!(probe.type_of("new int[3]"), "int[]");
}

#[test]
fn uses_project_sources_and_leaves_the_unknown_unknown() {
    let probe = Probe::new(
        "package app;\npublic class App {\n  void run(Helper h) {\n    var a = h.size();\n    var b = Helper.make();\n    var c = missing.call();\n    Gone g = null;\n    var d = g.value();\n  }\n}\n",
        &[("app.Helper", "package app;\npublic class Helper {\n  public int size() { return 1; }\n  public static Helper make() { return null; }\n}\n")],
    );

    assert_eq!(probe.type_of("h.size()"), "int");
    assert_eq!(probe.type_of("Helper.make()"), "app.Helper");
    assert_eq!(probe.type_of("missing.call()"), "?");
    assert_eq!(probe.type_of("g.value()"), "?");
}

fn names<T>(items: &[T], name: impl Fn(&T) -> String) -> Vec<String> {
    items.iter().map(name).collect()
}

#[test]
fn answers_the_visible_members_a_type_inherits() {
    let base = "package app;\npublic class Base implements Runnable {\n  protected int count;\n  private int hidden;\n  public static String NAME = \"b\";\n  public void run() {}\n  static void util() {}\n  private void secret() {}\n}\n";
    let text = "package app;\npublic class App extends Base {\n  int own;\n}\n";
    let probe = Probe::new(text, &[("app.Base", base)]);

    let class = &text[text.find("public class App").unwrap()..text.rfind('}').unwrap() + 1];
    let span = probe.span(class);
    let members = probe.at(&span).members_of(&span).cloned().expect("members");

    let mut fields = names(&members.inherited_fields, |f| f.name.clone());
    fields.sort();
    assert_eq!(fields, ["NAME", "count"]);
    let methods = names(&members.inherited_methods, |m| m.name.clone());
    for wanted in ["run", "util", "hashCode", "toString"] {
        assert!(methods.contains(&wanted.to_owned()), "{wanted} in {methods:?}");
    }
    assert!(!methods.contains(&"secret".to_owned()) && !methods.contains(&"<init>".to_owned()));
    let util: Vec<_> = members.inherited_methods.iter().filter(|m| m.name == "util").collect();
    assert!(util.len() == 1 && util[0].is_static);
    assert_eq!(names(&members.fields, |f| f.name.clone()), ["own"]);
}

#[test]
fn does_not_inherit_package_private_members_of_another_package() {
    let text = "package app;\npublic class App extends RuntimeException {\n  private static final long serialVersionUID = 1L;\n}\n";
    let probe = Probe::of(text);

    let class = &text[text.find("public class App").unwrap()..text.rfind('}').unwrap() + 1];
    let span = probe.span(class);
    let members = probe.at(&span).members_of(&span).cloned().expect("members");

    assert!(!names(&members.inherited_fields, |f| f.name.clone()).contains(&"serialVersionUID".to_owned()));
}

#[test]
fn answers_shapes_overrides_throws_and_constants() {
    let text = "package app;\nimport java.io.IOException;\n@Deprecated\npublic class App implements Comparable<App> {\n  @Override public int compareTo(App other) { return 0; }\n  @Override public String toString() { return \"a\"; }\n  public void read() throws IOException {}\n  public static final String KIND = \"user\";\n}\n";
    let probe = Probe::of(text);

    let class = &text[text.find("@Deprecated").unwrap()..text.rfind('}').unwrap() + 1];
    let span = probe.span(class);
    let facts = probe.at(&span);
    let shape = facts.shape_of(&span).cloned().expect("shape");
    assert_eq!(names(&shape.supertypes, |t| t.name.clone()), ["java.lang.Object", "java.lang.Comparable"]);
    assert_eq!(facts.at(&span).annotations, ["java.lang.Deprecated"]);

    let compare = "@Override public int compareTo(App other) { return 0; }";
    let span = probe.span(compare);
    let overrides = probe.at(&span).at(&span).overrides.clone();
    let found: Vec<(String, String)> = overrides.iter().map(|t| (t.name.clone(), t.declaring_type.clone().unwrap().name)).collect();
    assert_eq!(found, [("compareTo".to_owned(), "java.lang.Comparable".to_owned())]);
    let to_string = "@Override public String toString() { return \"a\"; }";
    let span = probe.span(to_string);
    assert_eq!(probe.at(&span).at(&span).overrides.len(), 1);
    let read = "public void read() throws IOException {}";
    let span = probe.span(read);
    assert_eq!(names(&probe.at(&span).at(&span).thrown, |t| t.name.clone()), ["java.io.IOException"]);
    let span = probe.span("\"user\"");
    assert!(matches!(probe.at(&span).constant(&span), Some(ConstantValue::Text(text)) if text == "user"));
    assert_eq!(shape.kind, TypeKind::Class);
}

#[test]
fn tells_a_lambda_result_a_method_reference_result_and_a_complete_throws_list() {
    let text = "package app;\nimport java.io.IOException;\nimport java.util.function.Function;\npublic class App {\n  void read() throws IOException {}\n  void gone() throws Missing {}\n  void run(Function<String, Integer> f) {\n    run((String s) -> s.length());\n    run(String::length);\n    run(String::trim);\n  }\n}\n";
    let probe = Probe::of(text);
    let result = |code: &str| {
        let span = probe.span(code);
        probe.at(&span).function_result(&span).map(|t| t.name.clone())
    };
    assert_eq!(result("(String s) -> s.length()").as_deref(), Some("int"));
    assert_eq!(result("String::length").as_deref(), Some("int"));
    assert_eq!(result("String::trim").as_deref(), Some("java.lang.String"));
    let complete = |code: &str| {
        let span = probe.span(code);
        probe.at(&span).thrown_complete(&span)
    };
    assert!(complete("void read() throws IOException {}"));
    assert!(!complete("void gone() throws Missing {}"));
}

const HELPERS: &str = "package app;\npublic interface Shape { double area(); default String label() { return \"s\"; } }\n";
const KINDS: &str = "package app;\npublic enum Kind { A, B; static Kind first() { return A; } }\n";
const POINT: &str = "package app;\npublic record Point(int x, int y) implements Shape { public double area() { return 0; } }\n";
const SOURCE: &str = r#"package app;
import static java.lang.Math.max;
import java.util.*;
import java.util.function.*;
import java.io.*;
@SuppressWarnings("all")
public class App<T extends Number> extends Object implements Comparable<App<T>>, Serializable {
  static final int LIMIT = 0x10 + 010 + 0b11;
  static final long BIG = 10_000L * 2;
  static final double RATIO = 1.5e2 / 2;
  static final float SMALL = 2.5f;
  static final String TEXT = "a" + LIMIT + 'c';
  static final char LETTER = 'x';
  static final boolean FLAG = !false;
  T value;
  int[][] grid = new int[2][3];
  List<? extends Number> numbers;
  public int compareTo(App<T> other) { return 0; }
  <R> R convert(Function<T, R> function) { return function.apply(value); }
  static int sum(int... values) { return values.length; }
  void run(Shape shape, Kind kind, Point point, Object any, String name) throws IOException {
    int a = max(1, 2);
    long b = a + BIG;
    double c = a / 2.0 - b * 3 % 2;
    boolean d = a > 1 && b < 2 || c >= 3 ^ !FLAG;
    int e = d ? 1 : 2;
    Integer f = d ? null : 3;
    Object g = d ? "s" : Integer.valueOf(1);
    int h = a << 2 >> 1 >>> 1;
    int i = -a + +e - ~h;
    a += 2; a++; --a;
    String s1 = name + a + 1.5 + 'c' + true;
    var list = new ArrayList<String>();
    list.add("x");
    for (String item : list) { s1 = item.trim(); }
    for (int idx = 0; idx < 3; idx++) { grid[idx][0] = idx; }
    try (BufferedReader reader = new BufferedReader(new StringReader(s1))) {
      String line = reader.readLine();
    } catch (IOException | IllegalStateException failure) {
      Throwable t = failure;
    } finally {
      a = 0;
    }
    switch (kind) { case A: a = 1; break; default: a = 2; }
    int r = switch (kind) { case A -> 1; case B -> 2; };
    String desc = switch (a) { case 1 -> "one"; default -> { yield "many"; } };
    if (any instanceof String text && !text.isEmpty()) { text.length(); }
    Runnable run = () -> System.out.println(s1);
    Supplier<String> supplier = () -> { return s1; };
    BiFunction<Integer, Integer, Integer> add = (x, y) -> x + y;
    Comparator<String> byLength = Comparator.comparing(String::length);
    Map<String, List<Integer>> map = new HashMap<>();
    map.computeIfAbsent("k", key -> new ArrayList<>()).add(1);
    Optional<String> maybe = Optional.of(name).map(String::trim).filter(v -> !v.isEmpty());
    String joined = String.join(",", list);
    int total = sum(1, 2, 3) + sum() + sum(new int[] {1});
    Class<?> type = String.class;
    Object copy = (Object) shape;
    double area = shape.area() + point.x() + kind.ordinal() + Kind.first().ordinal();
    String label = shape.label() + Kind.A + new Point(1, 2).y();
    Object anonymous = new Object() { public String toString() { return "x"; } };
    this.value = null;
    App.this.grid = null;
    int length = grid.length + grid[0].length;
    char ch = LETTER;
    long cast = (long) a + (int) c;
    assert a > 0 : "positive";
    synchronized (this) { a++; }
    label: while (a < 10) { a++; if (a > 5) break label; else continue; }
    do { a--; } while (a > 0);
    throw new IOException("x");
  }
  interface Inner { int go(); }
  static class Nested<K, V extends Comparable<V>> { K key; V val; Nested(K k) { key = k; } }
  enum Mode { ON(1), OFF(2); final int code; Mode(int code) { this.code = code; } }
  record Pair<L, R>(L left, R right) { Pair { } }
  @interface Marker { String value() default "x"; }
}
"#;

#[test]
fn types_the_forms_of_java_without_losing_the_known_ones() {
    let probe = Probe::new(SOURCE, &[("app.Shape", HELPERS), ("app.Kind", KINDS), ("app.Point", POINT)]);

    assert_eq!(probe.type_of("max(1, 2)"), "int");
    assert_eq!(probe.type_of("a + BIG"), "long");
    assert_eq!(probe.type_of("d ? 1 : 2"), "int");
    assert_eq!(probe.type_of("name + a + 1.5 + 'c' + true"), "java.lang.String");
    assert_eq!(probe.type_of("new ArrayList<String>()"), "java.util.ArrayList<java.lang.String>");
    assert_eq!(probe.type_of("item.trim()"), "java.lang.String");
    assert_eq!(probe.type_of("reader.readLine()"), "java.lang.String");
    assert_eq!(probe.type_of("shape.area()"), "double");
    assert_eq!(probe.type_of("point.x()"), "int");
    assert_eq!(probe.type_of("kind.ordinal()"), "int");
    assert_eq!(probe.type_of("Kind.first()"), "app.Kind");
    assert_eq!(probe.type_of("String.join(\",\", list)"), "java.lang.String");
    assert_eq!(probe.type_of("grid.length"), "int");
    assert_eq!(probe.type_of("String.class"), "java.lang.Class<java.lang.String>");
    assert_eq!(probe.type_of("(long) a + (int) c"), "long");
}

fn members_body(statements: &str) -> String {
    format!("package app;\nimport java.util.*;\npublic class App implements Runnable {{\n  String name = \"n\";\n  Runnable task;\n  public void run() {{}}\n  void go() {{\n{statements}\n  }}\n}}\n")
}

#[test]
fn a_call_target_carries_the_annotations_of_the_method_found_in_the_jdk() {
    let probe = Probe::of(&members_body("    var a = Arrays.asList(\"a\");"));

    let target = probe.call("Arrays.asList(\"a\")").expect("target");

    assert!(target.annotations.contains(&"java.lang.SafeVarargs".to_owned()));
    assert!(target.parameter_annotations.iter().all(Vec::is_empty));
}

#[test]
fn a_call_target_carries_the_annotations_of_its_declaring_type() {
    let probe = Probe::of(&members_body("    task.run();"));

    let target = probe.call("task.run()").expect("target");

    assert!(target.declaring_annotations.contains(&"java.lang.FunctionalInterface".to_owned()));
}

#[test]
fn the_overridden_methods_carry_their_annotations_too() {
    let probe = Probe::of(&members_body(""));
    let span = probe.span("public void run() {}");

    let overridden = probe.at(&span).at(&span).overrides.clone();

    assert_eq!(overridden.len(), 1);
    assert_eq!(overridden[0].declaring_type.clone().expect("type").name, "java.lang.Runnable");
    assert!(overridden[0].declaring_annotations.contains(&"java.lang.FunctionalInterface".to_owned()));
}

#[test]
fn a_method_declaration_has_its_own_call_target_with_the_type_parameters_in_scope() {
    let text = members_body("").replace("  void go() {", "  <Q> void pick(Q value) {}\n  void go() {");
    let probe = Probe::of(&text);
    let span = probe.span("<Q> void pick(Q value) {}");

    let target = probe.at(&span).at(&span).call.clone().expect("target");

    assert_eq!(target.name, "pick");
    assert_eq!(target.type_parameters, ["Q"]);
    assert!(target.declaring_type_parameters.is_empty());
}

#[test]
fn the_members_of_a_jdk_type_include_its_methods_fields_and_every_supertype() {
    let probe = Probe::of(&members_body("    var n = name;"));
    let span = probe.span("name");

    let members = probe.at(&span).members_of(&span).cloned().expect("members");

    assert!(members.methods.iter().any(|m| m.name == "length" && !m.is_static));
    assert!(members.fields.iter().any(|f| f.name == "CASE_INSENSITIVE_ORDER" && f.is_static));
    let ancestors = names(&members.ancestors, |t| t.name.clone());
    for wanted in ["java.lang.Object", "java.lang.CharSequence", "java.lang.Comparable"] {
        assert!(ancestors.contains(&wanted.to_owned()), "{wanted} in {ancestors:?}");
    }
    let unique: std::collections::HashSet<&String> = ancestors.iter().collect();
    assert_eq!(unique.len(), ancestors.len());
}

#[test]
fn the_members_of_a_project_class_carry_their_annotations() {
    let probe = Probe::new(
        &members_body("    app.Helper h = null;\n    var n = h;"),
        &[("app.Helper", "package app;\n@Deprecated\npublic class Helper {\n  public static final int SIZE = 3;\n  @Deprecated public void old() {}\n}\n")],
    );
    let span = probe.span("h");

    let members = probe.at(&span).members_of(&span).cloned().expect("members");

    assert_eq!(members.annotations, ["java.lang.Deprecated"]);
    assert_eq!(names(&members.fields, |f| f.name.clone()), ["SIZE"]);
    let old: Vec<_> = members.methods.iter().filter(|m| m.name == "old").collect();
    assert!(old.len() == 1 && old[0].annotations == ["java.lang.Deprecated"]);
}

#[test]
fn a_type_no_library_or_source_holds_has_no_members() {
    let probe = Probe::of(&members_body("    missing.Lib lib = null;\n    var n = lib;"));
    let span = probe.span("lib");

    assert!(probe.at(&span).members_of(&span).is_none());
}

fn components_body(statements: &str) -> String {
    format!("package app;\nimport java.util.*;\npublic class App {{\n  void go() {{\n{statements}\n  }}\n}}\n")
}

#[test]
fn the_members_of_a_parameterized_type_carry_the_members_of_its_type_arguments() {
    let probe = Probe::of(&components_body("    List<String> names = null;\n    var n = names;"));
    let span = probe.span("names");

    let members = probe.at(&span).members_of(&span).cloned().expect("members");

    assert_eq!(members.components.len(), 1);
    let element = &members.components[0];
    assert!(element.known());
    assert_eq!(element.ty.clone().expect("type").name, "java.lang.String");
    assert!(element.shape.clone().expect("shape").is_final);
    let ancestors = names(&element.members.clone().expect("members").ancestors, |t| t.name.clone());
    assert!(ancestors.contains(&"java.lang.CharSequence".to_owned()) && ancestors.contains(&"java.lang.Object".to_owned()));
}

#[test]
fn the_members_of_an_array_type_carry_the_members_of_its_element_type() {
    let probe = Probe::of(&components_body("    Integer[] numbers = null;\n    var n = numbers;"));
    let span = probe.span("numbers");

    let members = probe.at(&span).members_of(&span).cloned().expect("members");

    assert_eq!(members.components.len(), 1);
    let element = &members.components[0];
    assert_eq!(element.ty.clone().expect("type").name, "java.lang.Integer");
    let ancestors = names(&element.members.clone().expect("members").ancestors, |t| t.name.clone());
    assert!(ancestors.contains(&"java.lang.Number".to_owned()));
}

#[test]
fn a_type_argument_that_is_not_a_class_is_an_unknown_component() {
    let probe = Probe::of(&components_body("    List<int[]> arrays = null;\n    var n = arrays;"));
    let span = probe.span("arrays");

    let members = probe.at(&span).members_of(&span).cloned().expect("members");

    assert_eq!(members.components, [ward_analysis_api::domain::types::TypeComponent::default()]);
}

const CALLER: &str = "package app;\npublic class App {\n  void go() {\n    Helpers.send(\"/x\", null);\n  }\n}\n";
const HELPERS_SOURCE: &str = "package app;\npublic class Helpers {\n  static String send(String url, String body) { return url; }\n}\n";
const MARKED: &str = "org.jspecify.annotations.NullMarked";

#[test]
fn a_callee_in_a_marked_package_is_marked() {
    let probe = Probe::new(
        CALLER,
        &[("app.Helpers", HELPERS_SOURCE), ("app.package-info", "@org.jspecify.annotations.NullMarked\npackage app;\n")],
    );

    let target = probe.call("Helpers.send(\"/x\", null)").expect("target");

    assert!(target.declaring_annotations.contains(&MARKED.to_owned()));
}

#[test]
fn a_callee_in_a_package_without_a_scope_is_not_marked() {
    let probe = Probe::new(CALLER, &[("app.Helpers", HELPERS_SOURCE)]);

    let target = probe.call("Helpers.send(\"/x\", null)").expect("target");

    assert!(!target.declaring_annotations.contains(&MARKED.to_owned()));
}

#[test]
fn the_declarations_of_a_marked_package_carry_its_scope() {
    let text = "package app;\npublic class App {\n  String name;\n}\n";
    let probe = Probe::new(text, &[("app.package-info", "@org.jspecify.annotations.NullMarked\npackage app;\n")]);
    let span = probe.span("String name;");

    assert_eq!(probe.at(&span).at(&span).scopes, [MARKED]);
}

#[test]
fn generic_classes_substitute_their_type_arguments_and_bound_their_variables() {
    let probe = Probe::new(
        "package app;\nimport java.util.*;\npublic class App<T extends Number> {\n  T value;\n  List<T> items;\n  void go(Box<String> box, Map.Entry<String, Integer> entry) {\n    var a = value.intValue();\n    var b = items.get(0);\n    var c = box.get();\n    var d = entry.getKey();\n    var e = this.value;\n  }\n}\n",
        &[("app.Box", "package app;\npublic class Box<V> {\n  public V get() { return null; }\n}\n")],
    );

    assert_eq!(probe.type_of("value.intValue()"), "int");
    assert_eq!(probe.type_of("items.get(0)"), "java.lang.Object");
    assert_eq!(probe.type_of("box.get()"), "java.lang.String");
    assert_eq!(probe.type_of("entry.getKey()"), "java.lang.String");
}

#[test]
fn nullness_annotations_of_source_declarations_are_facts() {
    let text = "package app;\nimport org.jspecify.annotations.Nullable;\npublic class App {\n  @Nullable String name;\n  void go(@Nullable String arg) {}\n}\n";
    let probe = Probe::of(text);
    let span = probe.span("@Nullable String name;");

    let annotations = probe.at(&span).at(&span).annotations.clone();

    assert_eq!(annotations, ["org.jspecify.annotations.Nullable"]);
    assert_eq!(probe.nullness("@Nullable String name;"), ward_analysis_api::domain::types::Nullness::Nullable);
}

#[test]
fn declared_types_and_floating_constants_are_facts() {
    let probe = Probe::of(&body("    java.io.File file = null;\n    float half = 1.5f * 2;"));

    assert_eq!(probe.type_of("java.io.File"), "java.io.File");
    let span = probe.span("1.5f * 2");
    let facts = probe.at(&span);
    assert_eq!(facts.constant(&span), Some(&ConstantValue::Double(3.0)));
}

#[test]
fn a_class_header_names_the_shape_of_its_superclass() {
    let text = "class Impl extends Shape {\n}\nabstract class Shape {\n}\n";
    let probe = Probe::of(text);
    let at = text.find("Shape").unwrap();
    let span = ward_analysis_api::domain::ir::Span::from_byte_range(text, at..at + "Shape".len()).unwrap();

    let shape = probe.at(&span).shape_of(&span).cloned().expect("shape");

    assert!(shape.is_abstract);
}

#[test]
fn a_call_with_explicit_type_arguments_has_a_target() {
    let text = "class S {\n  String run(String v) {\n    return U.<String>pick(v);\n  }\n}\nclass U {\n  static <T> T pick(T v) {\n    return v;\n  }\n}\n";
    let probe = Probe::of(text);

    let call = probe.call("U.<String>pick(v)").expect("call");

    assert_eq!(call.name, "pick");
}

#[test]
fn the_override_of_an_interface_method_is_a_fact_of_its_declaration() {
    let text = "interface A {\n  void go();\n}\ninterface B extends A {\n  default void go() {}\n}\n";
    let probe = Probe::of(text);
    let span = probe.span("default void go() {}");

    let overrides = probe.at(&span).at(&span).overrides.clone();

    assert_eq!(overrides.len(), 1);
}

#[test]
fn a_class_declaration_has_its_own_type() {
    let text = "class Name {\n}\n";
    let probe = Probe::of(text);
    let span = probe.span("class Name {\n}");

    assert_eq!(probe.at(&span).type_of(&span).map(|ty| ty.name.clone()), Some("Name".to_owned()));
}

#[test]
fn an_annotation_declared_in_source_extends_the_annotation_interface() {
    let text = "class Impl implements Marker {\n}\n@interface Marker {\n}\n";
    let probe = Probe::of(text);
    let span = probe.span("class Impl implements Marker {\n}");

    let members = probe.at(&span).members_of(&span).cloned().expect("members");

    assert!(members.ancestors.iter().any(|a| a.name == "java.lang.annotation.Annotation"));
}

const ANNOTATED_SOURCE: &str = r#"class App {
  boolean run(Box<String> box) {
    return box.has("k", 1);
  }
}
@Tag(name = "box", paths = "root")
class Box<K> {
  @Tag(name = "a\\b\"c", paths = {"x", "y"}, on = true, type = String.class, mode = Mode.FAST, n = 3, inner = @Inner(v = "z"))
  boolean has(@com.google.errorprone.annotations.CompatibleWith("K") Object key, int plain) {
    return false;
  }
}
"#;

#[test]
fn the_values_of_the_annotations_of_a_source_method_and_class_are_facts_of_its_call() {
    let probe = Probe::of(ANNOTATED_SOURCE);

    let call = probe.call("box.has(\"k\", 1)").expect("target");

    let one = |key: &str| call.annotation_values.get(key).cloned().unwrap_or_default();
    assert_eq!(one("Tag#name"), ["a\\b\"c"]);
    assert_eq!(one("Tag#paths"), ["x", "y"]);
    assert_eq!(one("Tag#on"), ["true"]);
    assert_eq!(one("Tag#type"), ["java.lang.String"]);
    assert_eq!(one("Tag#mode"), ["FAST"]);
    assert_eq!(one("Tag#n"), ["3"]);
    assert_eq!(one("Inner#v"), ["z"]);
    assert_eq!(call.declaring_annotation_values.get("Tag#name"), Some(&vec!["box".to_owned()]));
    assert_eq!(call.declaring_annotation_values.get("Tag#paths"), Some(&vec!["root".to_owned()]));
}

#[test]
fn the_compatible_with_value_of_each_parameter_of_a_source_method_is_a_fact_of_its_call() {
    let probe = Probe::of(ANNOTATED_SOURCE);

    let call = probe.call("box.has(\"k\", 1)").expect("target");

    assert_eq!(call.compatible_with, ["K", ""]);
}

#[test]
fn a_jdk_method_gives_the_values_of_its_annotations_from_the_class_file() {
    let probe = Probe::of("class App {\n  void run(Thread thread) {\n    thread.stop();\n  }\n}\n");

    let call = probe.call("thread.stop()").expect("target");

    assert_eq!(call.annotation_values.get("java.lang.Deprecated#since"), Some(&vec!["1.2".to_owned()]));
    assert_eq!(call.annotation_values.get("java.lang.Deprecated#forRemoval"), Some(&vec!["true".to_owned()]));
}

const LIBRARY: [(&str, &str); 3] = [
    (
        "com/google/errorprone/annotations/CompatibleWith.java",
        "package com.google.errorprone.annotations;\n@java.lang.annotation.Retention(java.lang.annotation.RetentionPolicy.RUNTIME)\npublic @interface CompatibleWith { String value(); }\n",
    ),
    (
        "lib/Tag.java",
        "package lib;\n@java.lang.annotation.Retention(java.lang.annotation.RetentionPolicy.RUNTIME)\npublic @interface Tag { String name(); String[] paths() default {}; boolean on() default false; Class<?> type() default Object.class; Thread.State state() default Thread.State.NEW; int n() default 0; }\n",
    ),
    (
        "lib/Box.java",
        "package lib;\n@Tag(name = \"box\")\npublic class Box<K> {\n  @Tag(name = \"x\", paths = {\"a\", \"b\"}, on = true, type = String.class, state = Thread.State.BLOCKED, n = 3)\n  public boolean has(@com.google.errorprone.annotations.CompatibleWith(\"K\") Object key, int plain) { return false; }\n}\n",
    ),
];

fn javac() -> Option<PathBuf> {
    let file = if cfg!(windows) { "javac.exe" } else { "javac" };
    let home = std::env::var_os("JAVA_HOME").map(|home| PathBuf::from(home).join("bin").join(file));
    let on_path = std::env::var_os("PATH").and_then(|paths| std::env::split_paths(&paths).map(|dir| dir.join(file)).find(|path| path.is_file()));
    home.filter(|path| path.is_file()).or(on_path)
}

/// The class files of `LIBRARY`, built with the JDK's `javac` into a scratch directory.
fn library_classes() -> Option<PathBuf> {
    let root = std::env::temp_dir().join(format!("ward-jvm-annotations-{}", std::process::id()));
    let classes = root.join("classes");
    std::fs::create_dir_all(&classes).ok()?;
    let mut command = Command::new(javac()?);
    command.arg("-d").arg(&classes);
    for (path, source) in LIBRARY {
        let file = root.join("src").join(path);
        std::fs::create_dir_all(file.parent()?).ok()?;
        std::fs::write(&file, source).ok()?;
        command.arg(&file);
    }
    command.status().ok()?.success().then_some(classes)
}

#[test]
fn a_class_file_gives_the_values_of_its_annotations_and_the_compatible_with_of_its_parameters() {
    let Some(classes) = library_classes() else {
        eprintln!("SKIPPED: no javac in JAVA_HOME or on the PATH");
        return;
    };
    let base = Arc::new(JdkImage::from_environment().expect("a JDK to read classes from"));
    let library = Arc::new(ClasspathLibrary::new(base, std::slice::from_ref(&classes)));
    let probe = Probe::over(library, "class App {\n  boolean run(lib.Box<String> box) {\n    return box.has(\"k\", 1);\n  }\n}\n", &[]);

    let call = probe.call("box.has(\"k\", 1)").expect("target");

    let one = |key: &str| call.annotation_values.get(key).cloned().unwrap_or_default();
    assert_eq!(call.compatible_with, ["K", ""]);
    assert_eq!(one("lib.Tag#name"), ["x"]);
    assert_eq!(one("lib.Tag#paths"), ["a", "b"]);
    assert_eq!(one("lib.Tag#on"), ["true"]);
    assert_eq!(one("lib.Tag#type"), ["java.lang.String"]);
    assert_eq!(one("lib.Tag#state"), ["BLOCKED"]);
    assert_eq!(one("lib.Tag#n"), ["3"]);
    assert_eq!(call.declaring_annotation_values.get("lib.Tag#name"), Some(&vec!["box".to_owned()]));
    let _ = std::fs::remove_dir_all(classes.parent().expect("root"));
}

// Whether a call needs the array it passes as its variadic argument, as the resolver finds it among
// the overloads, the own and the inherited ones (#1373).
const VARARGS_SOURCE: &str = r#"
import static other.Tools.pick;

class Base {
  static void inherited(int... values) {}
}

class Box {
  Box(Object... values) {}
  Box(Object value) {}
}

class App extends Base {
  static void flags(boolean... values) {}
  static void flags(Boolean... values) {}
  static void one(Object value) {}
  static void one(Object... values) {}
  static void some(Object... values) {}
  static void pair(Object first, Object second) {}
  static void pair(Object... values) {}
  static void bytes(byte... values) {}
  static void words(String... values) {}
  static void rows(String[]... values) {}
  static void inherited(Integer... values) {}

  void run(Object[] held, String word) {
    flags(new boolean[] {true});
    flags(new Boolean[] {false, false});
    one(new Object[] {"single"});
    some(new Object[] {null});
    some(new Object[] {held});
    pair(new Object[] {"a", "b"});
    bytes(new byte[] {1});
    inherited(new int[] {2});
    pick(new String[] {"picked"});
    new Box(new Object[] {"boxed"});

    some(new Object[] {word, null});
    some(new Object[] {});
    words(new String[] {"w", word});
    rows(new String[][] {{"r"}});
    pair(new Object[] {"a", "b", "c"});
    new Box(new Object[] {"x", "y"});
  }
}
"#;

const VARARGS_TOOLS: &str = r"
package other;

public class Tools {
  public static void pick(String... values) {}
  public static void pick(Object value) {}
  public static void pick(String value) {}
}
";

#[test]
fn an_array_that_chooses_the_method_is_needed_and_one_that_does_not_is_not() {
    let probe = Probe::new(VARARGS_SOURCE, &[("other.Tools", VARARGS_TOOLS)]);
    let needed = |call: &str| {
        let span = probe.span(call);
        probe.at(&span).varargs_array_needed(&span)
    };
    for call in [
        "flags(new boolean[] {true})",
        "flags(new Boolean[] {false, false})",
        "one(new Object[] {\"single\"})",
        "some(new Object[] {null})",
        "some(new Object[] {held})",
        "pair(new Object[] {\"a\", \"b\"})",
        "bytes(new byte[] {1})",
        "inherited(new int[] {2})",
        "pick(new String[] {\"picked\"})",
        "new Box(new Object[] {\"boxed\"})",
    ] {
        assert!(needed(call), "{call}");
    }
    for call in [
        "some(new Object[] {word, null})",
        "some(new Object[] {})",
        "words(new String[] {\"w\", word})",
        "rows(new String[][] {{\"r\"}})",
        "pair(new Object[] {\"a\", \"b\", \"c\"})",
        "new Box(new Object[] {\"x\", \"y\"})",
    ] {
        assert!(probe.call(call).is_some(), "{call} resolves");
        assert!(!needed(call), "{call}");
    }
}

fn overridden_types(base: &str, text: &str, method: &str) -> Vec<String> {
    let others = [("base.Base", base)];
    let probe = Probe::new(text, &others);
    let span = probe.span(method);
    let facts = probe.at(&span);
    facts.at(&span).overrides.iter().map(|t| t.declaring_type.clone().expect("type").name).collect()
}

#[test]
fn a_package_private_method_is_overridden_only_from_its_own_package() {
    let base = "package base;\npublic class Base {\n  void hidden() {}\n  protected void open() {}\n}\n";
    let other = "package app;\nimport base.Base;\nclass App extends Base {\n  public void hidden() {}\n  public void open() {}\n}\n";
    let same = "package base;\nclass App extends Base {\n  public void hidden() {}\n}\n";

    assert_eq!(overridden_types(base, other, "public void hidden() {}"), Vec::<String>::new());
    assert_eq!(overridden_types(base, other, "public void open() {}"), ["base.Base"]);
    assert_eq!(overridden_types(base, same, "public void hidden() {}"), ["base.Base"]);
}

#[test]
fn a_method_that_overrides_a_widening_override_also_overrides_the_package_private_one() {
    let base = "package base;\npublic class Base {\n  void hidden() {}\n}\n";
    let middle = "package base;\npublic class Middle extends Base {\n  @Override public void hidden() {}\n}\n";
    let text = "package app;\nimport base.Middle;\nclass App extends Middle {\n  public void hidden() {}\n}\n";
    let probe = Probe::new(text, &[("base.Base", base), ("base.Middle", middle)]);
    let span = probe.span("public void hidden() {}");

    let found: Vec<String> = probe.at(&span).at(&span).overrides.iter().map(|t| t.declaring_type.clone().expect("type").name).collect();

    assert_eq!(found, ["base.Middle", "base.Base"]);
}

// The law of Demeter over these facts, with the classes of the chain in other files.
const PART: &str = "package shop;\npublic class Part {\n  public void use() {}\n}\n";

fn reported(owner: &str, text: &str) -> usize {
    let probe = Probe::new(text, &[("shop.Part", PART), ("shop.Owner", owner)]);
    let facts = probe.every_expression();
    law_of_demeter(Vec::new())(&probe.tree(), &facts).len()
}

fn caller(chain: &str) -> String {
    format!("package shop;\nclass App {{\n  void run(Owner owner) {{\n    {chain};\n  }}\n}}\n")
}

#[test]
fn a_method_of_another_file_that_returns_a_field_or_a_new_object_is_no_reach() {
    let owner = "package shop;\npublic class Owner {\n  private Part held;\n  public Part part() { return held; }\n  public Part fresh() { return create(); }\n  private Part create() { Part made = new Part(); return made; }\n}\n";

    assert_eq!(reported(owner, &caller("owner.part().use()")), 0);
    assert_eq!(reported(owner, &caller("owner.fresh().use()")), 0);
    let made = "package shop;\npublic class Owner {\n  public Part made(int size) { return new Part(); }\n  public Part made(String name) { return new Part(); }\n  public Part picked(int size) { return new Part(); }\n  public Part picked(String name) { return Shelf.current; }\n}\nclass Shelf { static Part current; }\n";
    assert_eq!(reported(made, &caller("owner.made(1).use()")), 0);
    assert_eq!(reported(made, &caller("owner.picked(1).use()")), 1);
}

#[test]
fn a_method_that_returns_a_part_of_something_else_is_a_reach() {
    let owner = "package shop;\npublic class Owner {\n  private Owner next;\n  public Part found() { return next.lookup(); }\n  public Part lookup() { return null; }\n}\n";

    assert_eq!(reported(owner, &caller("owner.found().use()")), 1);
}

#[test]
fn a_private_field_of_a_superclass_counts_and_an_override_decides_for_itself() {
    let base = "package shop;\npublic class Base {\n  private Part held;\n  public Part part() { return held; }\n}\n";
    let owner = "package shop;\npublic class Owner extends Base {\n}\n";
    let over = "package shop;\npublic class Owner extends Base {\n  Owner next;\n  @Override public Part part() { return next.part(); }\n}\n";
    let with_base = |owner: &str| {
        let probe = Probe::new(&caller("owner.part().use()"), &[("shop.Part", PART), ("shop.Base", base), ("shop.Owner", owner)]);
        let facts = probe.every_expression();
        law_of_demeter(Vec::new())(&probe.tree(), &facts).len()
    };

    assert_eq!(with_base(owner), 0);
    assert_eq!(with_base(over), 1);
}

#[test]
fn an_interface_accessor_with_a_setter_twin_and_a_choice_of_own_data_are_no_reach() {
    let pair = "package shop;\npublic interface Owner {\n  Part part();\n  Owner part(Part part);\n  Part other();\n}\n";
    let choice = "package shop;\npublic class Owner {\n  private static final Part NONE = new Part();\n  public Part end(boolean set) { return set ? make() : NONE; }\n  private Part make() { return new Part(); }\n}\n";

    assert_eq!(reported(pair, &caller("owner.part().use()")), 0);
    assert_eq!(reported(pair, &caller("owner.other().use()")), 1);
    assert_eq!(reported(choice, &caller("owner.end(true).use()")), 0);
}

#[test]
fn a_method_that_returns_its_own_object_behind_a_cast_is_no_reach() {
    let owner = "package shop;\npublic class Owner {\n  public Part cast() { return (Part) (Object) this; }\n  public Part self() { return (Part) this; }\n}\n";

    assert_eq!(reported(owner, &caller("owner.self().use()")), 0);
    assert_eq!(reported(owner, &caller("owner.cast().use()")), 0);
}

#[test]
fn a_cast_field_and_a_constant_of_the_class_are_own_data_and_a_cast_stranger_is_not() {
    let owner = "package shop;\npublic class Owner {\n  static final Part NONE = new Part();\n  private Object held;\n  public Part cast() { return (Part) held; }\n  public Part none() { return Owner.NONE; }\n  public Part foreign() { return Shelf.NONE; }\n  public Part looked(java.util.Map<String, Object> all) { return (Part) all.get(\"k\"); }\n}\nclass Shelf { static Part NONE; }\n";

    assert_eq!(reported(owner, &caller("owner.cast().use()")), 0);
    assert_eq!(reported(owner, &caller("owner.none().use()")), 0);
    assert_eq!(reported(owner, &caller("owner.foreign().use()")), 1);
    assert_eq!(reported(owner, &caller("owner.looked(null).use()")), 1);
}

#[test]
fn an_accessor_of_a_generic_base_class_is_no_reach() {
    let plain = "package shop;\npublic class Owner extends Base<Owner> {}\nabstract class Base<T extends Base<T>> {\n  Part part = new Part();\n  public Part part() { return part; }\n}\n";
    let both = "package shop;\npublic class Owner extends Base<Owner> implements Whole {}\ninterface Whole extends Common<Whole> {}\ninterface Common<T extends Common<T>> { Part part(); T part(Part part); }\nabstract class Base<T extends Common<T>> implements Common<T> {\n  Part part = new Part();\n  public Part part() { return part; }\n  public T part(Part part) { return null; }\n}\n";
    let nested = "package shop;\npublic class Owner extends Outer.Base<Owner> {}\nclass Outer {\n  abstract static class Base<T extends Base<T>> {\n    Part part = new Part();\n    public Part part() { return part; }\n  }\n}\n";
    let twin = "package shop;\npublic interface Owner extends Common<Owner> {}\ninterface Common<T extends Common<T>> { Part part(); T part(Part part); }\n";

    let counts: Vec<usize> = [plain, both, nested, twin].iter().map(|owner| reported(owner, &caller("owner.part().use()"))).collect();
    assert_eq!(counts, [0, 0, 0, 0]);
}

#[test]
fn a_result_of_a_class_that_was_not_read_is_no_reach() {
    let unread = "package shop;\npublic class Owner {\n  Owner next;\n  public gone.Part part() { return next.part(); }\n}\n";
    let read = "package shop;\npublic class Owner {\n  Owner next;\n  public Part part() { return next.part(); }\n}\n";

    assert_eq!(reported(unread, &caller("owner.part().use()")), 0);
    assert_eq!(reported(read, &caller("owner.part().use()")), 1);
}

#[test]
fn a_local_the_method_made_is_a_friend_and_one_it_was_given_is_not() {
    let owner = "package shop;\npublic class Owner {\n  Owner next;\n  public Owner clone() { return new Owner(); }\n  public Part part() { return next.part(); }\n}\n";

    assert_eq!(reported(owner, &caller("Owner made = new Owner(); made.part().use()")), 0);
    assert_eq!(reported(owner, &caller("Owner copy = owner.clone(); copy.part().use()")), 0);
    assert_eq!(reported(owner, &caller("Owner given = owner; given.part().use()")), 1);
    assert_eq!(reported(owner, &caller("Owner made = new Owner(); made = owner; made.part().use()")), 1);
}

#[test]
fn a_method_that_returns_a_local_given_a_stranger_later_is_a_reach() {
    let owner = "package shop;\npublic class Owner {\n  Owner next;\n  public Part swapped() { Part p = new Part(); p = next.lookup(); return p; }\n  public Part filled() { Part p = null; if (next == null) p = new Part(); return p; }\n  public Part lookup() { return null; }\n}\n";

    assert_eq!(reported(owner, &caller("owner.swapped().use()")), 1);
    assert_eq!(reported(owner, &caller("owner.filled().use()")), 0);
}

/// The `equals(Object)` a value of the type uses, as its members list it.
fn equals_of(members: &TypeMembers) -> Option<&CallTarget> {
    let object = |m: &&CallTarget| m.name == "equals" && m.parameters.len() == 1 && m.parameters[0].name == "java.lang.Object";
    members.methods.iter().find(object).or_else(|| members.inherited_methods.iter().find(object))
}

fn expression_body(probe: &Probe, token: &str) -> Option<EqualsBody> {
    let span = probe.span(token);
    let facts = probe.at(&span);
    equals_of(facts.members_of(&span)?)?.equals_body.as_deref().cloned()
}

/// The facts of `new Subject()` over `classes`, which declare `Subject`.
fn subject(classes: &str) -> Option<EqualsBody> {
    let text = format!("package app;\n{classes}\nclass App {{\n  Object run() {{ return new Subject(); }}\n}}\n");
    expression_body(&Probe::of(&text), "new Subject()")
}

fn equals_class(equals: &str) -> String {
    format!("class Subject {{\n  public boolean equals(Object o) {{ {equals} }}\n}}")
}

#[test]
fn only_a_comparison_with_this_is_identity() {
    for equals in ["return this == o;", "return (o == this);"] {
        assert!(subject(&equals_class(equals)).expect(equals).identity, "{equals}");
    }
    for equals in ["return this == o || o instanceof Subject;", "if (o == null) return false; return this == o;", "return o != this;"] {
        assert!(!subject(&equals_class(equals)).expect(equals).identity, "{equals}");
    }
}

#[test]
fn a_comparison_of_both_classes_is_seen() {
    for equals in ["return o != null && getClass() == o.getClass();", "if (o == null || o.getClass() != this.getClass()) return false; return true;"] {
        assert!(subject(&equals_class(equals)).expect(equals).compares_class, "{equals}");
    }
    for equals in ["return o.getClass() == Subject.class;", "return o instanceof Subject;"] {
        assert!(!subject(&equals_class(equals)).expect(equals).compares_class, "{equals}");
    }
}

#[test]
fn the_inherited_equals_counts_when_equality_needs_it() {
    let parent = "class Base {\n  public boolean equals(Object o) { return o != null && getClass() == o.getClass(); }\n}\n";
    let child = |equals: &str| subject(&format!("{parent}class Subject extends Base {{\n  public boolean equals(Object o) {{ {equals} }}\n}}")).expect("a body");
    for equals in ["return super.equals(o);", "return o instanceof Subject && super.equals(o);", "if (o == null || !super.equals(o)) { return false; } return true;"] {
        assert!(child(equals).compares_class, "{equals}");
    }
    for equals in ["return o instanceof Subject || super.equals(o);", "return o instanceof Subject;", "if (!super.equals(o)) { return o != null; } return true;"] {
        assert!(!child(equals).compares_class, "{equals}");
    }
    let identity = subject("class Base {\n  public boolean equals(Object o) { return this == o; }\n}\nclass Subject extends Base {\n  public boolean equals(Object o) { return super.equals(o); }\n}");
    assert!(identity.expect("a body").identity);
    assert!(subject("class Subject {\n  public boolean equals(Object o) { return super.equals(o); }\n}").expect("a body").identity);
}

#[test]
fn accessors_are_followed_through_casts_bindings_and_getters() {
    let classes = "class Subject {\n  int left() { return 1; }\n  int key() { return left(); }\n  int right() { return 2; }\n  int size() { return 3; }\n  int other() { return 4; }\n  public boolean equals(Object o) {\n    if (!(o instanceof Subject that)) return false;\n    var same = (Subject) o;\n    return that.key() == key() && same.right() == this.right() && ((Subject) o).size() == 3 && o.hashCode() == 0;\n  }\n}";
    assert_eq!(subject(classes).expect("a body").accessors, ["hashCode", "key", "left", "right", "size"]);
}

#[test]
fn jdk_classes_are_read_from_their_code() {
    let text = "package app;\nclass App {\n  void run(java.text.MessageFormat format, Object plain, java.util.AbstractList<String> list, java.util.AbstractMap<String, String> items) {\n    use(format); use(plain); use(list); use(items);\n  }\n}\n";
    let signatures: Arc<dyn JvmLibrary> = jdk_for_release(Some(17)).expect("a JDK to read classes from");
    for probe in [Probe::of(text), Probe::over(signatures, text, &[])] {
        let argument = |token: &str| argument_body(&probe, text, token);
        let format = argument("format").expect("MessageFormat");
        assert!(format.compares_class && !format.identity);
        assert!(argument("plain").expect("Object").identity);
        assert!(!argument("list").expect("AbstractList").identity);
        let items = argument("items").expect("AbstractMap");
        assert!(!items.identity && items.accessors.contains(&"size".to_owned()), "{:?}", items.accessors);
    }
}

/// The body for the argument of `use(token)` in `text`.
fn argument_body(probe: &Probe, text: &str, token: &str) -> Option<EqualsBody> {
    let start = text.find(&format!("use({token})")).expect("a use") + "use(".len();
    let span = Span::from_byte_range(text, start..start + token.len()).expect("span");
    let facts = probe.at(&span);
    equals_of(facts.members_of(&span)?)?.equals_body.as_deref().cloned()
}

#[test]
fn a_throwing_method_of_an_enum_can_be_overridden_by_a_constant_and_a_static_one_cannot() {
    let text = "class App {\n  void run(Unit unit) {\n    unit.size();\n    Unit.fail();\n  }\n}\nenum Unit {\n  ONE { @Override int size() { return 1; } };\n  int size() { throw new AssertionError(); }\n  static int fail() { throw new AssertionError(); }\n}\n";
    let probe = Probe::of(text);

    assert!(!probe.call("unit.size()").expect("target").never_returns);
    assert!(probe.call("Unit.fail()").expect("target").never_returns);
}
