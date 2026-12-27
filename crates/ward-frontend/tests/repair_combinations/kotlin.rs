//! Kotlin repairs no text: its recent and rare forms stand next to each other and to usual code.

use crate::support::Forms;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;

const RECENT: &[&str] = &[
    "context(logger: Logger)\nfun log(message: String) = logger.info(message)",
    "fun guarded(x: Any) = when (x) { is String if x.isEmpty() -> 0; else -> 1 }",
    "val price = $$\"\"\"cost: $$value and $plain\"\"\"",
    "@JvmInline\nvalue class Id(val raw: Long)",
    "data object Empty",
    "sealed interface Shape { data class Circle(val r: Double) : Shape }",
    "fun interface Predicate<T> { fun test(value: T): Boolean }",
    "fun <T> solid(value: T & Any): Any = value",
    "val open = 1..<10",
    "fun cont() { for (i in 0..9) { if (i == 1) continue; if (i == 2) break } }",
    "val handler: suspend (Int) -> Unit = { it.toString() }",
    "enum class Color { RED, GREEN; companion object { val all = entries } }",
    "val String.last: Char get() = this[length - 1]",
    "inline fun <reified T> typed(noinline block: () -> T) = T::class",
    "val label = loop@ for (a in b) { break@loop }",
    "fun named() { call(a = 1, b = *array) }",
    "typealias Handler<T> = (T) -> Unit",
];

const USUAL: &[&str] = &[
    "fun main() { val a = listOf(1, 2); a.map { it * 2 }.forEach(::println) }",
    "class Person(val name: String, var age: Int = 0) { override fun toString() = \"$name ${age + 1}\" }",
    "object Single : Base(), Other { private const val LIMIT = 3 }",
    "fun check(x: Int) = if (x > 0) \"a\" else if (x < 0) \"b\" else \"c\"",
    "fun safe(a: String?) { val n = a?.length ?: return; try { n!! } catch (e: Exception) { throw e } finally { } }",
    "val text = \"context(a) when data value $1\" // context(x)",
    "fun destructured(p: Pair<Int, Int>) { val (a, b) = p; val f = { (c, d): Pair<Int, Int> -> c + d } }",
    "interface Repo<out T : Any> where T : Comparable<Any> { suspend fun all(): List<T> }",
    "var counter: Int = 0\n    private set",
    "fun spread(vararg xs: Int) = xs.sum()",
    "fun context(value: Int) = value",
    "val lazyValue by lazy { object : Runnable { override fun run() = Unit } }",
];

const FORMS: Forms = Forms {
    repaired: RECENT,
    usual: USUAL,
    headers: &[],
    not_read: &[],
    other_tree: &[],
    not_read_together: &[],
    containers: &["kotlinFile", "preamble"],
};

#[test]
fn a_kotlin_form_changes_nothing_of_another() {
    FORMS.assert_pairs(&KotlinFrontend::shape_text);
}

#[test]
fn every_kotlin_form_together_reads_as_each_alone() {
    FORMS.assert_together(&KotlinFrontend::shape_text);
}
