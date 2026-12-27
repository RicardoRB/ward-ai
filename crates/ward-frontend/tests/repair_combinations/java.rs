//! Java: each form is a whole type declaration, but for the `import` forms.

use crate::support::Forms;
use ward_frontend::infrastructure::java::JavaFrontend;

/// The one known gap that stands only before the types.
const HEADERS: &[&str] = &["import module java.base;"];

const REPAIRED: &[&str] = &[
    // Qualified record patterns.
    "class Qualified { void m(Object o) { if (o instanceof J.Some(int n)) { use(n); } } }",
    "class QualifiedCase { int m(Object o) { return switch (o) { case a.b.Some(var x) when x.y(1) -> 1; default -> 0; }; } }",
    "class QualifiedList { void m(Object o) { switch (o) { case J.Some(_), J.Empty() -> use(0); default -> use(1); } } }",
    "class Nested { boolean m(Object o) { return o instanceof Pair(J.Some(var a), J . /* c */ Deep.Some(var b)); } }",
    // `final` after `case` and on components.
    "class CaseFinal { void m(Object o) { switch (o) { case final String s -> use(s); default -> use(0); } } }",
    "class ColonFinal { void m(Object o) { switch (o) { case final Integer i: break; default: break; } } }",
    "class Component { void m(Object o) { if (o instanceof Point(final int x, final int y)) { use(x); } } }",
    "class CaseComponent { void m(Object o) { switch (o) { case Point(final int x, var y) -> use(x); default -> use(0); } } }",
    // Annotated varargs.
    "class Varargs { void m(String @Nullable ... values) { } }",
    "class VarargsTwo { <T> void m(T @A(\"a\") @b.C\n    ... values) { use(values); } }",
    // The gaps of the grammar.
    "class Flexible { Flexible(int x) { check(x); super(x); } }",
    "class Several { void m(Object o) { switch (o) { case Integer _, Long _ -> use(o); default -> use(0); } } }",
    "class Calls { void m(Object o) { switch (o) { case Empty(), Gone() -> use(0); default -> use(1); } } }",
];

const USUAL: &[&str] = &[
    "record Point(int x, int y) { Point { check(x); } }",
    "class Plain { void m(Object o) { if (o instanceof final String s) { use(s); } } }",
    "class Patterns { int m(Object o) { return switch (o) { case Some(int n) when n > a.b(1) -> n; case Box<?>(_) -> 2; case null, default -> 0; }; } }",
    "class Labels { void m(int k) { switch (k) { case 1, 2: a.b(c); break; case Outer.CONSTANT: break; default: return; } } }",
    "class Loops { void m() { for (final int i : values) { if (i > 0) break; else continue; } } }",
    "class Variadic { void m(final String... values) { m(values); } }",
    "@interface Marker { String[] value() default {}; }",
    "class Annotated { @Deprecated @SuppressWarnings(\"...\") void m(@Nullable String a) { } }",
    "class Words { String s = \"case final a.B(var x) instanceof @A ...\"; // case final\n  /* super(x); import module m; */ }",
    "class Block { String s = \"\"\"\n case a.B(var x) @A ...\n\"\"\"; }",
    "class Supers extends Base { Supers(int x) { super(x); this.x = x; } void n() { super.n(); } }",
    "class Modular { Module module = null; void m() { module = Modular.class.getModule(); a.module.b(); } }",
    "class Generic<T extends Comparable<? super T>> { <U> U m(java.util.List<? extends T> in) { return null; } }",
    "class Lambdas { Runnable r = () -> run(); Object f = (java.util.function.Function<Integer, Integer>) x -> x + 1; }",
    "sealed interface Shape permits Circle, Square { }",
    "enum Level { LOW, HIGH; int m() { return switch (this) { case LOW -> 1; case HIGH -> { yield 2; } }; } }",
    "class Tries { void m() { try (var a = open(); b) { } catch (A | B e) { throw e; } finally { done(); } } }",
];

const FORMS: Forms = Forms {
    repaired: REPAIRED,
    usual: USUAL,
    headers: HEADERS,
    not_read: &[],
    other_tree: &[],
    not_read_together: &[],
    containers: &["compilationunit"],
};

#[test]
fn a_java_repair_changes_only_its_own_form() {
    FORMS.assert_pairs(&JavaFrontend::shape_text);
}

#[test]
fn every_java_form_together_reads_as_each_alone() {
    FORMS.assert_together(&JavaFrontend::shape_text);
}
