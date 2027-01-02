//! What the rules that ask for the callee of a call decide from the file alone, and what they read
//! from the facts of a project of several files.
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::Certainty;
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::domain::checks::kotlin::syntax_rows::{
    forbidden_method_call, named_arguments, unnecessary_braces_around_trailing_lambda,
};
use ward_lang_jvm::domain::checks::finder_checks::TypedHitCheck;

#[path = "common/kotlin_project.rs"]
mod kotlin_project;

use kotlin_project::unit;

fn arguments() -> TypedHitCheck {
    named_arguments(3, "{value}".to_owned())
}

fn output() -> TypedHitCheck {
    forbidden_method_call(BTreeSet::from(["print".to_owned(), "println".to_owned()]), "{value}".to_owned())
}

fn braces() -> TypedHitCheck {
    let standard = ["associateBy", "filter", "forEach", "let", "map", "run"].iter().map(|name| (*name).to_owned()).collect();
    unnecessary_braces_around_trailing_lambda(standard, "braces".to_owned())
}

fn lines(found: Vec<RuleMatch>) -> Vec<usize> {
    lines_of(found, Certainty::High)
}

fn lines_of(found: Vec<RuleMatch>, certainty: Certainty) -> Vec<usize> {
    found.into_iter().filter(|found| found.certainty == certainty).filter_map(|found| found.span).map(|span| span.start_line()).collect()
}

/// The lines `check` reports in `source` with no type fact.
fn alone(check: &TypedHitCheck, source: &str) -> Vec<usize> {
    let main = unit("Main.kt", source);
    let tree = KotlinFrontend.parse(&main).tree;
    lines(check.matches_typed(&tree, &main, &UnitTypeFacts::default()))
}

/// The lines `check` reports with low certainty in `source` with no type fact.
fn guessed(check: &TypedHitCheck, source: &str) -> Vec<usize> {
    let main = unit("Main.kt", source);
    let tree = KotlinFrontend.parse(&main).tree;
    lines_of(check.matches_typed(&tree, &main, &UnitTypeFacts::default()), Certainty::Low)
}

/// The lines `check` reports in `source` beside the file `other`, with the native facts.
fn beside(check: &TypedHitCheck, source: &str, other: &str) -> Vec<usize> {
    lines(kotlin_project::beside(check, source, other, &[FactKind::Call, FactKind::Members, FactKind::Shape]))
}

#[test]
fn the_declaration_in_the_file_says_which_arguments_can_be_named() {
    let named = "fun f(a: Int, b: Int, c: Int, d: Int) {}\nfun g() = f(1, 2, 3, 4)\n";
    assert_eq!(alone(&arguments(), named), [2]);
    let vararg = "fun f(vararg a: Int) {}\nfun g() = f(1, 2, 3, 4)\n";
    assert_eq!(alone(&arguments(), vararg), Vec::<usize>::new());
    let late = "class C(a: Int, b: Int, c: Int, vararg rest: Int)\nfun g() = C(1, 2, 3, 4, 5)\n";
    assert_eq!(alone(&arguments(), late), Vec::<usize>::new());
}

#[test]
fn a_local_value_or_an_imported_name_is_not_the_declaration_of_the_file() {
    let value = "fun f(a: Int, b: Int, c: Int, d: Int) {}\nfun g(f: (Int, Int, Int, Int) -> Unit) = f(1, 2, 3, 4)\n";
    assert_eq!(alone(&arguments(), value), Vec::<usize>::new());
    let imported = "import a.f\nfun g() = f(1, 2, 3, 4)\nclass C { fun f(a: Int, b: Int, c: Int, d: Int) {} }\n";
    assert_eq!(alone(&arguments(), imported), Vec::<usize>::new());
}

#[test]
fn print_is_the_standard_one_unless_something_nearer_has_the_name() {
    let free = "class C { fun println(a: String) {} }\nfun g() { println(\"x\") }\nfun kotlinOwn() = print(1)\n";
    assert_eq!(alone(&output(), free), [2, 3]);
    let imported = "import kotlin.io.println\nfun g() = println(\"x\")\n";
    assert_eq!(alone(&output(), imported), [2]);
    let member = "open class Base { fun println(a: String) {} }\nclass C : Base() {\n    fun g() = println(\"x\")\n}\n";
    assert_eq!(alone(&output(), member), Vec::<usize>::new());
    let inherited = "open class Base\nclass C : Base() {\n    fun g() = println(\"x\")\n}\n";
    assert_eq!(alone(&output(), inherited), [3]);
    let other_arity = "fun println(a: Int, b: Int) {}\nfun g() = println(\"x\")\n";
    assert_eq!(alone(&output(), other_arity), [2]);
    let receiver = "fun Sheet.dump() {\n    println(\"x\")\n}\n";
    assert_eq!(alone(&output(), receiver), Vec::<usize>::new());
    // With no type fact at all, as without a JDK, nothing is guessed.
    assert_eq!(guessed(&output(), receiver), Vec::<usize>::new());
    let block = "fun g() {\n    client.get(\"/\").apply {\n        println(\"x\")\n    }\n}\n";
    assert_eq!(guessed(&output(), block), Vec::<usize>::new());
    // A receiver written under another name may have it: a bounded type parameter or an alias.
    let renamed = "import a.Sheet as Page\ntypealias Out = a.Sheet\nfun Page.one() = print(1)\nfun Out.two() = print(2)\nfun <T : Sheet> T.three() = print(3)\nfun <T> T.four() where T : Sheet = print(4)\n";
    assert_eq!(guessed(&output(), renamed), Vec::<usize>::new());
    // A member of an own writer is the callee, inside `with` and `apply` too.
    let writer = "class Out { fun print(a: String) {} }\nfun g(out: Out) {\n    with(out) { print(\"x\") }\n    out.apply { print(\"y\") }\n}\nfun Out.more() = print(\"z\")\n";
    assert_eq!(alone(&output(), writer), Vec::<usize>::new());
    assert_eq!(guessed(&output(), writer), Vec::<usize>::new());
}

#[test]
fn the_order_of_the_parameters_in_the_file_says_whether_the_lambda_can_follow() {
    let last = "fun f(a: Int, block: () -> Unit) {}\nfun g() = f(1, { })\n";
    assert_eq!(alone(&braces(), last), [2]);
    let first = "fun f(block: () -> Unit, a: Int = 0) {}\nfun g() = f({ })\n";
    assert_eq!(alone(&braces(), first), Vec::<usize>::new());
    let vararg = "class C { fun run(vararg blocks: () -> Unit) {}\n    fun g() = run({ })\n}\n";
    assert_eq!(alone(&braces(), vararg), Vec::<usize>::new());
    let unknown = "fun g(target: Target) = target.addListener(\"x\", { })\n";
    assert_eq!(alone(&braces(), unknown), Vec::<usize>::new());
}

const WORKER: &str = "package shop\nclass Worker : Base() {\n    fun report() {\n        println(\"x\")\n    }\n}\n";

#[test]
fn an_ancestor_declared_in_another_file_of_the_project_leaves_print_unknown() {
    let base = "package shop\nopen class Base {\n    fun println(vararg parts: String) {}\n}\n";
    assert_eq!(beside(&output(), WORKER, base), Vec::<usize>::new());
    let silent = "package shop\nopen class Base\n";
    assert_eq!(beside(&output(), WORKER, silent), [4]);
    let library = "package shop\nclass Worker : Thread() {\n    fun report() {\n        println(\"x\")\n    }\n}\n";
    assert_eq!(beside(&output(), library, silent), [4]);
}

#[test]
fn a_class_of_another_file_does_not_say_which_parameter_takes_many_values() {
    let other = "package shop\nclass Log {\n    fun add(tag: String, vararg parts: Any) {}\n}\n";
    let source = "package shop\nclass Shop(private val log: Log) {\n    fun open() {\n        log.add(\"a\", \"b\", \"c\", \"d\", \"e\")\n        log.add(\"a\", { })\n    }\n}\n";
    assert_eq!(beside(&arguments(), source, other), Vec::<usize>::new());
    assert_eq!(beside(&braces(), source, other), Vec::<usize>::new());
}

#[test]
fn a_standard_name_is_reported_on_a_receiver_known_to_take_the_lambda_last() {
    let property = "class C {\n    private val names: List<String> = emptyList()\n    fun f() {\n        names.forEach({ })\n    }\n}\n";
    assert_eq!(alone(&braces(), property), [4]);
    let chain = "fun f(xs: List<Int>?) {\n    listOf(1).map({ it })\n    xs?.filter { true }?.map({ it })\n    \"a\".let({ it })\n}\n";
    assert_eq!(alone(&braces(), chain), [2, 3, 4]);
    let own = "class Job { fun run(step: () -> Unit) {} }\nfun f(job: Job) = job.run({ })\n";
    assert_eq!(alone(&braces(), own), [2]);
}

#[test]
fn a_standard_name_on_an_unknown_receiver_is_not_reported() {
    let lambda = "fun f(xs: List<Job>) = xs.forEach { it.map({ }) }\n";
    assert_eq!(alone(&braces(), lambda), Vec::<usize>::new());
    let shadowed = "class C(private val names: List<Int>) {\n    fun f() {\n        val names = other()\n        names.map({ it })\n        names.filter { true }.map({ it })\n    }\n}\n";
    assert_eq!(alone(&braces(), shadowed), Vec::<usize>::new());
    let redeclared = "class List\nfun f(xs: Rows, ys: List) {\n    xs.map({ it })\n    ys.map({ it })\n}\n";
    assert_eq!(alone(&braces(), redeclared), [4]);
    let extension = "fun <T> List<T>.map(block: (T) -> Unit, limit: Int = 0) {}\nfun f(xs: List<Int>) = xs.map({ })\n";
    assert_eq!(alone(&braces(), extension), Vec::<usize>::new());
}

#[test]
fn a_class_of_another_file_may_take_the_lambda_before_a_default() {
    let other = "package shop\nclass Job {\n    fun run(step: () -> Unit, retries: Int = 0) {}\n}\n";
    let source = "package shop\nclass Shop(private val job: Job) {\n    fun open() {\n        job.run({ })\n    }\n}\n";
    assert_eq!(beside(&braces(), source, other), Vec::<usize>::new());
    assert_eq!(alone(&braces(), source), Vec::<usize>::new());
}

#[test]
fn a_method_of_the_jdk_takes_its_lambda_last_and_no_named_arguments() {
    let source = "import java.util.concurrent.Executor\nimport java.util.logging.Logger\nclass Jobs(private val pool: Executor, private val log: Logger) {\n    fun start() {\n        pool.execute({ })\n        log.logp(null, \"a\", \"b\", \"c\")\n    }\n}\n";
    assert_eq!(beside(&braces(), source, "package other\n"), [5]);
    assert_eq!(beside(&arguments(), source, "package other\n"), Vec::<usize>::new());
}

const PEN: &str = "class Pen { fun draw(a: Int, b: Int, c: Int, d: Int) {} }\n";

/// The lines `named-arguments` reports in `source` after the class `Pen`, counted from `source`.
fn pen_lines(source: &str) -> Vec<usize> {
    alone(&arguments(), &format!("{PEN}{source}")).into_iter().map(|line| line - 1).collect()
}

#[test]
fn a_local_declared_after_the_call_does_not_say_what_the_name_is() {
    let later = "fun f() {\n    pen.draw(1, 2, 3, 4)\n    val pen = Pen()\n}\n";
    assert_eq!(pen_lines(later), Vec::<usize>::new());
    let hidden = "fun f(pen: Pen) {\n    pen.draw(1, 2, 3, 4)\n    val pen: Other = other()\n    pen.draw(1, 2, 3, 4)\n}\n";
    assert_eq!(pen_lines(hidden), [2]);
}

#[test]
fn a_type_parameter_an_alias_and_two_classes_of_the_name_leave_the_class_unknown() {
    let generic = "fun <Pen : Sink> f(pen: Pen) = pen.draw(1, 2, 3, 4)\n";
    assert_eq!(pen_lines(generic), Vec::<usize>::new());
    let outer = "class Box<Pen>(private val pen: Pen) {\n    fun f() = pen.draw(1, 2, 3, 4)\n}\n";
    assert_eq!(pen_lines(outer), Vec::<usize>::new());
    let alias = "typealias Pen = Sink\nfun f(pen: Pen) = pen.draw(1, 2, 3, 4)\n";
    assert_eq!(pen_lines(alias), Vec::<usize>::new());
    let twice = "object Desk { class Pen }\nfun f(pen: Pen) = pen.draw(1, 2, 3, 4)\n";
    assert_eq!(pen_lines(twice), Vec::<usize>::new());
    let qualified = "fun f(pen: Desk.Pen) = pen.draw(1, 2, 3, 4)\nfun g(make: (Int) -> Pen) = make.draw(1, 2, 3, 4)\n";
    assert_eq!(pen_lines(qualified), Vec::<usize>::new());
}

#[test]
fn a_nearer_declaration_of_the_name_decides_or_leaves_the_receiver_unknown() {
    let when = "val pen = Pen()\nfun f() = when (val pen = next()) {\n    else -> pen.draw(1, 2, 3, 4)\n}\n";
    assert_eq!(pen_lines(when), Vec::<usize>::new());
    let destructured = "val pen = Pen()\nfun f() {\n    val (pen, other) = next()\n    pen.draw(1, 2, 3, 4)\n}\n";
    assert_eq!(pen_lines(destructured), Vec::<usize>::new());
    let looped = "val pen = Pen()\nfun f(all: List<Sink>) {\n    for (pen in all) pen.draw(1, 2, 3, 4)\n    try { } catch (pen: Fault) { pen.draw(1, 2, 3, 4) }\n}\n";
    assert_eq!(pen_lines(looped), Vec::<usize>::new());
    let got = "class C {\n    val pen: Pen get() = next()\n    fun f() = pen.draw(1, 2, 3, 4)\n}\n";
    assert_eq!(pen_lines(got), Vec::<usize>::new());
    let smart = "fun f(pen: Pen) {\n    with(pen) { pen.draw(1, 2, 3, 4) }\n}\n";
    assert_eq!(pen_lines(smart), [2]);
}

#[test]
fn a_constructor_call_is_not_one_when_something_else_has_the_name() {
    let function = "fun Pen(): Sink = sink()\nfun f() = Pen().draw(1, 2, 3, 4)\n";
    assert_eq!(pen_lines(function), Vec::<usize>::new());
    let value = "fun f(Pen: () -> Sink) = Pen().draw(1, 2, 3, 4)\n";
    assert_eq!(pen_lines(value), Vec::<usize>::new());
    let imported = "import a.Pen\nfun f() = Pen().draw(1, 2, 3, 4)\n";
    let source = format!("{}{PEN}", imported);
    assert_eq!(alone(&arguments(), &source), Vec::<usize>::new());
    let shadowed = "val made = Pen()\nclass C {\n    fun Pen(): Sink = sink()\n    fun f() = made.draw(1, 2, 3, 4)\n}\n";
    assert_eq!(pen_lines(shadowed), Vec::<usize>::new());
}

#[test]
fn an_implicit_receiver_hides_a_property_but_not_a_parameter() {
    let property = "class C(private val pen: Pen, private val sheet: Sheet) {\n    fun f() {\n        with(sheet) { pen.draw(1, 2, 3, 4) }\n        sheet.apply { pen.draw(1, 2, 3, 4) }\n    }\n}\n";
    assert_eq!(pen_lines(property), Vec::<usize>::new());
    let parameter = "fun f(pen: Pen, sheet: Sheet) {\n    with(sheet) { pen.draw(1, 2, 3, 4) }\n    with(pen) { pen.draw(1, 2, 3, 4) }\n}\n";
    assert_eq!(pen_lines(parameter), [2, 3]);
    let extension = "val pen = Pen()\nfun Sheet.f() = pen.draw(1, 2, 3, 4)\nfun g() = pen.draw(1, 2, 3, 4)\n";
    assert_eq!(pen_lines(extension), [3]);
}

#[test]
fn an_object_name_that_is_also_imported_is_not_read_as_the_object() {
    let object = "class Desk {\n    object Tool { fun use(a: Int, b: Int, c: Int, d: Int) {} }\n    fun f() = Tool.use(1, 2, 3, 4)\n}\n";
    assert_eq!(alone(&arguments(), object), [3]);
    let imported = format!("import a.Tool\n{object}");
    assert_eq!(alone(&arguments(), &imported), Vec::<usize>::new());
}

const NEAR: &str = "package shop\nimport x.Json\nclass Near(val a: Json, val b: Json, val c: Json, val d: Json)\n";

#[test]
fn the_constructor_of_a_class_of_the_file_stands_under_a_parent_that_is_not_read() {
    let unresolved = format!("{NEAR}class InBase(val j: Json) : Base() {{\n    fun near() = Near(j, j, j, j)\n}}\n");
    assert_eq!(alone(&arguments(), &unresolved), [5]);
    let silent = "package shop\nopen class Base\n";
    assert_eq!(beside(&arguments(), &unresolved, silent), [5]);
    let shadowed = "package shop\nopen class Base {\n    fun Near(a: Any, b: Any, c: Any, d: Any) {}\n}\n";
    // The member of the parent is what the call reaches then, and its parameters have names too.
    assert_eq!(beside(&arguments(), &unresolved, shadowed), [5]);
    let declared = format!("{unresolved}fun Near(a: Int, b: Int, c: Int, d: Int) {{}}\n");
    assert_eq!(beside(&arguments(), &declared, silent), [5]);
    let spread = "package shop\nclass Many(vararg val parts: Any)\nclass InBase : Base() {\n    fun many() = Many(1, 2, 3, 4)\n}\n";
    assert_eq!(alone(&arguments(), spread), Vec::<usize>::new());
}

#[test]
fn an_extension_on_a_library_class_without_the_name_prints_on_the_standard_output() {
    let other = "package shop\nclass Unrelated\n";
    let lacking = "package shop\nimport java.net.URI\nfun URI.one() {\n    println(\"x\")\n}\nfun <T : Any> java.net.URI.two(x: T) {\n    println(\"x\")\n}\n";
    assert_eq!(beside(&output(), lacking, other), [4, 7]);
    let writer = "package shop\nfun java.io.PrintWriter.six() {\n    println(\"x\")\n}\n";
    assert_eq!(beside(&output(), writer, other), Vec::<usize>::new());
    let unresolved = "package shop\nfun Sheet.dump() {\n    println(\"x\")\n}\nfun <T> T.log() {\n    println(\"x\")\n}\n";
    assert_eq!(beside(&output(), unresolved, other), Vec::<usize>::new());
    let projects = "package shop\nfun Format.one() {\n    println(\"x\")\n}\n";
    let format = "package shop\ninterface Format {\n    fun println(x: String)\n}\n";
    assert_eq!(beside(&output(), projects, format), Vec::<usize>::new());
    let orphan = "package shop\nclass Format : Missing()\n";
    assert_eq!(beside(&output(), projects, orphan), Vec::<usize>::new());
    let library_parent = "package shop\nimport java.util.Date\nclass Job : Date() {\n    fun log() {\n        println(\"x\")\n    }\n}\n";
    assert_eq!(beside(&output(), library_parent, other), [5]);
}

#[test]
fn a_range_from_an_integer_literal_is_built_by_the_standard_library() {
    let ranges = "fun f(n: Unknown) {\n    (0 until n).associateBy({ it }, { it })\n    (0..n).associateBy({ it }, { it })\n}\n";
    assert_eq!(alone(&braces(), ranges), [2, 3]);
    let own = "infix fun Int.until(n: Int): Job = Job()\nfun f(n: Int) = (0 until n).associateBy({ it }, { it })\n";
    assert_eq!(alone(&braces(), own), Vec::<usize>::new());
    let imported = "import dsl.until\nfun f(n: Int) = (0 until n).associateBy({ it }, { it })\n";
    assert_eq!(alone(&braces(), imported), Vec::<usize>::new());
    let unknown = "fun f() = (start()..end()).associateBy({ it }, { it })\nfun g() = load().associateBy({ it }, { it })\n";
    assert_eq!(alone(&braces(), unknown), Vec::<usize>::new());
}

#[test]
fn a_comment_between_members_does_not_hide_a_declaration() {
    let source = "class Handle : Closeable {\n    fun open(x: Int) = read(x, x, x, x)\n    abstract fun read(a: Int, b: Int, c: Int, d: Int): Int\n\n    /** Like the other one. */\n    abstract fun write(a: Int): Int\n\n    // the last one\n    abstract fun flush()\n}\n";
    assert_eq!(alone(&arguments(), source), [2]);
}

const PACK: &str = "package shop\nfun pack(a: Int, b: Int, c: Int, d: Int) {}\nfun Sheet.fill() {\n    pack(1, 2, 3, 4)\n}\n";

#[test]
fn a_function_of_the_file_stands_in_an_extension_unless_the_receiver_shows_one_that_takes_the_call() {
    assert_eq!(alone(&arguments(), PACK), [4]);
    let other_count = "package shop\nclass Sheet {\n    fun pack(a: Int, b: Int) {}\n}\n";
    assert_eq!(beside(&arguments(), PACK, other_count), [4]);
    let same_count = "package shop\nclass Sheet {\n    fun pack(a: Any, b: Any, c: Any, d: Any) {}\n}\n";
    assert_eq!(beside(&arguments(), PACK, same_count), Vec::<usize>::new());
    let recursive = "fun Node.visit(a: Int, b: Int, c: Int, d: Int) {\n    visit(a, b, c, d)\n}\n";
    assert_eq!(alone(&arguments(), recursive), [2]);
    let spread = "fun pack(vararg parts: Int) {}\nfun Sheet.fill() = pack(1, 2, 3, 4)\n";
    assert_eq!(alone(&arguments(), spread), Vec::<usize>::new());
}

const FORMAT_EXTENSION: &str = "package shop\nfun Format.one() {\n    println(\"x\")\n}\nfun <T : Any> Format.two(x: T) {\n    println(\"x\")\n}\n";

#[test]
fn a_project_class_of_another_file_whose_parents_are_all_read_prints_on_the_standard_output() {
    let plain = "package shop\ninterface Format {\n    fun encode(x: String): String\n}\n";
    assert_eq!(beside(&output(), FORMAT_EXTENSION, plain), [3, 6]);
    let far = "package shop\nopen class Base(val n: Int)\n";
    let child = "package shop\nclass C : Base(1) {\n    fun log() {\n        println(\"x\")\n    }\n}\n";
    assert_eq!(beside(&output(), child, far), [4]);
    for other in [
        "package shop\nclass Format {\n    fun println(x: String) {}\n}\n",
        "package shop\nclass Format {\n    fun println(x: Missing) {}\n}\n",
        "package shop\nclass Format(val println: (String) -> Unit)\n",
        "package shop\nclass Format {\n    val println = { x: String -> x }\n}\n",
        "package shop\nclass Format : Missing()\n",
        "package shop\nclass Format(x: Sink) : Missing by x\n",
        "package shop\ntypealias Parent = Missing\nclass Format : Parent()\n",
        "package shop\nopen class Middle : Missing()\nclass Format : Middle()\n",
        "package shop\nexpect class Format\n",
        "package shop\nclass Format : () -> Unit\n",
    ] {
        assert_eq!(beside(&output(), FORMAT_EXTENSION, other), Vec::<usize>::new(), "{other}");
    }
}

const PARTS: &str = "package shop\nclass Box(val a: Any, val b: Any, val c: Any, val d: Any) {\n    fun put(a: Any, b: Any, c: Any, d: Any) {}\n}\nclass Many(vararg val parts: Any)\nclass Sack {\n    fun add(vararg all: Any) {}\n}\nfun pour(a: Any, b: Any, c: Any, d: Any) {}\nfun spread(a: Any, vararg rest: Any) {}\n";

#[test]
fn a_call_into_another_file_counts_the_parameters_that_can_be_named() {
    let inside = "package shop\nclass U {\n    fun use(box: Box, sack: Sack, v: Any) {\n        box.put(v, v, v, v)\n        Box(v, v, v, v)\n        Many(v, v, v, v)\n        sack.add(v, v, v, v)\n        pour(v, v, v, v)\n        spread(v, v, v, v)\n    }\n}\n";
    assert_eq!(beside(&arguments(), inside, PARTS), [4, 5, 8]);
    let top = "package shop\nfun use(v: Any) {\n    pour(v, v, v, v)\n    spread(v, v, v, v)\n}\n";
    assert_eq!(beside(&arguments(), top, PARTS), [3]);
    let built = "package shop\nfun use(v: Any) {\n    Box(v, v, v, v)\n    Many(v, v, v, v)\n}\n";
    assert_eq!(beside(&arguments(), built, PARTS), [3]);
    let imported = "package other\nimport shop.pour\nfun use(v: Any) = pour(v, v, v, v)\n";
    assert_eq!(beside(&arguments(), imported, PARTS), [3]);
    let all = "package other\nimport shop.*\nfun use(v: Any) = pour(v, v, v, v)\n";
    assert_eq!(beside(&arguments(), all, PARTS), [3]);
    let unseen = "package other\nfun use(v: Any) = pour(v, v, v, v)\n";
    assert_eq!(beside(&arguments(), unseen, PARTS), Vec::<usize>::new());
    let hidden = "package shop\nfun use(v: Any) = pour(v, v, v, v)\n";
    assert_eq!(beside(&arguments(), hidden, "package shop\nprivate fun pour(a: Any, b: Any, c: Any, d: Any) {}\n"), Vec::<usize>::new());
}

#[test]
fn a_lambda_of_a_call_into_another_file_is_reported_when_it_is_the_last_parameter() {
    let other = "package shop\nfun check(a: Any, block: () -> Unit) {}\nfun spread(vararg all: () -> Unit) {}\nclass Box {\n    fun last(a: Any, block: () -> Unit) {}\n}\n";
    let inside = "package shop\nclass U {\n    fun use(box: Box, v: Any) {\n        check(v, { })\n        box.last(v, { })\n        spread({ })\n    }\n}\n";
    // The type facts name no member that takes a function type, so only the top-level call is known.
    assert_eq!(beside(&braces(), inside, other), [4]);
}

/// A call without a receiver does not reach an extension of another file, whether it is named like
/// a function of the standard library, imported with a star, or would hide the right function.
#[test]
fn an_extension_of_another_file_is_not_what_a_call_without_a_receiver_reaches() {
    let extension = "package shop\nfun Grid.listOf(a: Int, b: Int, c: Int, d: Int) {}\nfun <T> List<T>.verify(a: Int, block: () -> Unit) {}\n";
    let plain = "package shop\nclass Shop {\n    val all = listOf(1, 2, 3, 4)\n    fun open() {\n        verify(1, { })\n    }\n}\n";
    assert_eq!(beside(&arguments(), plain, extension), Vec::<usize>::new());
    assert_eq!(beside(&braces(), plain, extension), Vec::<usize>::new());
    let starred = "package other\nimport shop.*\nclass Shop {\n    val all = listOf(1, 2, 3, 4)\n}\n";
    assert_eq!(beside(&arguments(), starred, extension), Vec::<usize>::new());
    let both = "package lib\nfun pour(n: Int, a: Any, b: Any, c: Any) {}\nfun Sheet.pour(n: Int, vararg rest: Any) {}\n";
    let caller = "package shop\nimport lib.*\nclass Shop {\n    fun open() {\n        pour(1, 2, 3, 4)\n    }\n}\n";
    assert_eq!(beside(&arguments(), caller, both), [5]);
}

#[test]
fn an_extension_on_a_project_type_of_another_file_or_on_a_jdk_type_is_silent_only_when_it_has_the_name() {
    let other = "package shop\nopen class Printer {\n    fun println(x: String) {}\n}\nclass Journal : Printer()\nclass Plain\nclass Holder {\n    class Nested {\n        fun println(x: String) {}\n    }\n}\n";
    let source = "package shop\nimport java.io.PrintWriter\nfun Printer.a() = println(\"x\")\nfun Journal?.b() = println(\"x\")\nfun shop.Printer.c() = println(\"x\")\nfun Holder.Nested.d() = println(\"x\")\nfun PrintWriter.e() = println(\"x\")\nobject Box { fun Journal.f() = println(\"x\") }\nfun Plain.g() = println(\"x\")\nfun Sheet.h() = println(\"x\")\n";
    assert_eq!(beside(&output(), source, other), [9]);
    let found = kotlin_project::beside(&output(), source, other, &[FactKind::Call, FactKind::Members, FactKind::Shape]);
    assert_eq!(lines_of(found, Certainty::Low), [10]);
}
