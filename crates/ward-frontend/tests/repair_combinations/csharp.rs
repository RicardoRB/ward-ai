//! C#: each form is a whole declaration.

use crate::support::Forms;
use ward_frontend::infrastructure::csharp::CSharpFrontend;

const DECLARED_NAMES: &str = "class Declared { void M(int[] xs) { foreach (var with in xs) { var and = with; F(out var or, and); } } }";
const UNION: &str = "public union Pet(Cat, Dog);";
const GENERIC_UNION: &str = "union Named<T>(T, System.Collections.Generic.List<T>?) : IShape where T : class;";
const UNION_WITH_BODY: &str = "public partial union Shape(Circle, Square) { public int Sides() => 0; }";

/// A union after names that need renaming is still a syntax error (#1398).
const NOT_READ: &[(&str, &str)] = &[(DECLARED_NAMES, GENERIC_UNION)];

/// A union after names that need renaming is read as a local function (#1398).
const OTHER_TREE: &[(&str, &str)] = &[(DECLARED_NAMES, UNION), (DECLARED_NAMES, UNION_WITH_BODY)];

const REPAIRED: &[&str] = &[
    // `allows ref struct`.
    "class Ref<T> where T : allows ref struct { }",
    "interface IRef<T> where T : IDisposable, allows ref struct { void M(); }",
    // Unions, which are a method or an error to the grammar.
    UNION,
    GENERIC_UNION,
    UNION_WITH_BODY,
    // Arrays of tuple types.
    "class Tuples { (int, string)[] F(object o) => o as (int, string)[]; }",
    "class TupleTests { bool T(object o) => o is (int A, int B)?[] found && found.Length > 0; }",
    // Contextual keywords as names.
    "class Partials { void M() { int partial = 0; partial = 1; partial++; } }",
    "class Required { void M() { var required = 0; required.ToString(); required += 1; } }",
    "class Records { void M() { var record = new int[1]; record[0] = 2; } }",
    DECLARED_NAMES,
    "class Asyncs { bool M(bool async) { if (async) { return !async; } return async; } }",
    "class Awaits { void M() { int await = 1; await = 2; F(await); } }",
    "class Discards { object Q(int[] xs) => from _ in xs select 1; }",
    // Directives.
    "#if NEVER\nclass Off { void M( }\n#else\nclass On { }\n#endif",
    "#region kept\nclass Region { }\n#endregion",
    // Shapes the builder regroups or renames.
    "class Awaited { async Task F(A a) { var x = await a?.b; } }",
    "class Casts { object F(object x) => (Box)(x); }",
    "class Generics { bool F(object x) => (x is G<A, B> k); }",
    "class Chains { bool F(S s, bool x) => x || s?.M == 1; }",
    "class Nulls { bool F(object x, bool y) => x is null || y; }",
    "class Vars { void F() { var (a, b) = P(); if (P() is var (c, d)) { } } }",
];

const USUAL: &[&str] = &[
    "partial class Part { partial void Hook(); public required int Size { get; init; } }",
    "record Person(string Name, int Age);",
    "record struct Point(int X, int Y) { public Point Move() => this with { X = X + 1 }; }",
    "class Async { async Task<int> M(Task<int> t) { await t; return await F(async x => await x); } }",
    "class Logic { bool M(int v) => v is > 0 and < 10 or not 5; }",
    "class Calls { void M() { a.b(1); c.Where(x => x > 0).Select(x => x); } }",
    "class Switches { int M(object o) { switch (o) { case int i when i > a.b(1): return i; case var _: break; } return o switch { (1, 2) => 1, _ => 0 }; } }",
    "class Loops { void M(int[] xs) { foreach (var _ in xs) { if (xs.Length > 0) break; else continue; } } }",
    "class Words { string S = \"allows ref struct union partial await\"; /* #if union (A, B)[] */ char C = '#'; }",
    "class Commented { // union Pet(Cat, Dog);\n  int x; }",
    "class union { union M() => null; union P { get; set; } }",
    "class Tupled { (int, int) Pair; (int A, string B) M((int, int) p) => (p.Item1, \"b\"); }",
    "class Arrays { int[] F = new[] { 1, 2 }; (int, int)? M() => null; List<(int, int)> L; }",
    "class Query { object M(int[] a) => from x in a join y in a on x equals y into g where x > 0 select g; }",
    "class Interp { string M(int a) => $\"{a,5:#,##0} {{ #{a} }}\"; string R = \"\"\"\n  union Pet(Cat, Dog);\n  \"\"\"; }",
    "class Gen<T> where T : class, new() { T M<U>(U u) where U : T => new T(); }",
    "class Discard { void M() { _ = F(out _); } }",
];

const FORMS: Forms = Forms {
    repaired: REPAIRED,
    usual: USUAL,
    headers: &[],
    not_read: NOT_READ,
    other_tree: OTHER_TREE,
    not_read_together: &[],
    containers: &["prog", "compilation_unit"],
};

#[test]
fn a_csharp_repair_changes_only_its_own_form() {
    FORMS.assert_pairs(&CSharpFrontend::shape_text);
}

#[test]
fn every_csharp_form_together_reads_as_each_alone() {
    FORMS.assert_together(&CSharpFrontend::shape_text);
}
