use super::over;
use crate::infrastructure::facts::surface::{self, Surfaces};
use std::collections::BTreeMap;

fn surfaces(files: &[(&str, &str)]) -> Surfaces {
    Surfaces::new(files.iter().map(|(path, text)| ((*path).to_owned(), surface::read(text))).collect(), &BTreeMap::new(), "std")
}

/// How many bodies of the files can be too heavy.
fn heavy(files: &[&str]) -> usize {
    let paths: Vec<String> = (0..files.len()).map(|at| format!("src/f{at}.rs")).collect();
    let files: Vec<(&str, &str)> = paths.iter().map(String::as_str).zip(files.iter().copied()).collect();
    surfaces(&files).heavy().values().map(|bodies| bodies.starts.len()).sum()
}

fn function(body: &str) -> String {
    format!("fn f() {{\n{body}\n}}\n")
}

/// A line with one literal and one operation.
fn sums(times: usize) -> String {
    function(&"    x + 1;\n".repeat(times))
}

#[test]
fn each_limit_holds_on_one_side_and_not_on_the_other() {
    assert!(!over(2000, 2000, 0));
    assert!(over(2001, 2001, 0));
    assert!(!over(2001, 2000, 0), "the smaller of the two counts");
    assert!(!over(u64::MAX, 0, u64::MAX));
    assert!(!over(1000, 1000, 49));
    assert!(over(1000, 1000, 50));
    assert!(over(u64::MAX, u64::MAX, u64::MAX), "no overflow");
}

#[test]
fn a_plain_body_is_counted_by_its_literals_and_operations() {
    assert_eq!(heavy(&[&sums(2000)]), 0);
    assert_eq!(heavy(&[&sums(2001)]), 1);
    assert_eq!(heavy(&[&function(&"    x + 1u8;\n".repeat(3000))]), 0, "a suffix settles the type");
    assert_eq!(heavy(&[&function(&"    x = 1;\n".repeat(3000))]), 0, "an assignment is no operation");
    assert_eq!(heavy(&[&function(&"    x += 1;\n".repeat(2001))]), 1);
    assert_eq!(heavy(&[&function(&"    (|a| a)(x + 1);\n".repeat(224))]), 1, "closures multiply");
    assert_eq!(heavy(&[&function(&"    (|a| a)(x + 1);\n".repeat(222))]), 0);
    assert_eq!(heavy(&[&format!("const C: u8 = 0{};\n", " + 1".repeat(2001))]), 1);
    assert_eq!(heavy(&[&format!("static C: u8 = 0{};\n", " + 1".repeat(2001))]), 1);
}

/// `calls` calls of `name` with `args`.
fn calling(name: &str, args: &str, calls: usize) -> String {
    function(&format!("    {name}!({args});\n").repeat(calls))
}

/// A macro that writes fifty sums, far more than what a macro that nothing defines is taken for.
fn many_sums(name: &str) -> String {
    format!("macro_rules! {name} {{\n    ($x:expr) => {{\n        $x{}\n    }};\n}}\n", " + 1".repeat(50))
}

const SUM: &str = "macro_rules! sum {\n    ($x:expr) => {\n        $x + 1\n    };\n}\n";

#[test]
fn a_macro_of_the_project_counts_what_it_writes() {
    let calls = calling("sum", "a", 100);
    assert_eq!(heavy(&[SUM, &calls]), 0);
    assert_eq!(heavy(&[SUM, &calling("sum", "a", 2001)]), 1);
    let repeated = "macro_rules! all {\n    ($($x:expr),*) => {\n        $( $x += 1; )*\n    };\n}\n";
    let many = vec!["a"; 2001].join(", ");
    assert_eq!(heavy(&[repeated, &calling("all", &many, 1)]), 1, "a repetition counts once for each token given");
    assert_eq!(heavy(&[repeated, &calling("all", "a, b", 2)]), 0);
    let chained = "macro_rules! many {\n    ($x:expr) => {\n        sum!($x); sum!($x); sum!($x); sum!($x);\n    };\n}\n";
    assert_eq!(heavy(&[&many_sums("sum"), chained, &calling("many", "a", 11)]), 1, "a macro calls a macro");
    assert_eq!(heavy(&[chained, &calling("many", "a", 11)]), 0, "a macro that nothing defines writes little");
}

#[test]
fn the_arguments_of_the_standard_macros_count() {
    // Few calls, far too few for what each may write beside its arguments to count.
    let sums = vec!["x + 1"; 700].join(", ");
    assert_eq!(heavy(&[&function(&format!("    format!({sums});\n").repeat(3))]), 1);
    let nested = function(&format!("    assert!(matches!(x, y if y == format!({sums})));\n").repeat(3));
    assert_eq!(heavy(&[&nested]), 1, "in calls within calls");
    assert_eq!(heavy(&[&function(&format!("    format!({sums});\n"))]), 0);
}

#[test]
fn an_async_block_counts_as_a_closure() {
    let blocks = |line: &str| heavy(&[&function(&line.repeat(224))]);
    assert_eq!(blocks("    let _ = async { x + 1 };\n"), 1);
    assert_eq!(blocks("    let _ = gen { x + 1 };\n"), 1);
    assert_eq!(blocks("    let _ = { x + 1 };\n"), 0);
    assert_eq!(heavy(&[&calling("m", &"async { x + 1 }; ".repeat(224), 1)]), 1, "in a token tree");
}

#[test]
fn a_project_macro_of_a_name_that_may_be_defined_elsewhere_counts_its_arguments_too() {
    let nothing = "macro_rules! swallow {\n    ($($t:tt)*) => {};\n}\n";
    let sums = "x + 1; ".repeat(2001);
    assert_eq!(heavy(&[nothing, &calling("swallow", &sums, 1)]), 1);
}

#[test]
fn the_separator_of_a_repetition_belongs_to_it() {
    let all = "macro_rules! all {\n    ($($x:expr),*) => {\n        $( $x )&&*\n    };\n}\n";
    let given = |count: usize| calling("all", &vec!["1"; count].join(", "), 1);
    assert_eq!(heavy(&[all, &given(2001)]), 1);
    assert_eq!(heavy(&[all, &given(400)]), 0);
}

#[test]
fn a_file_that_the_current_edition_does_not_parse_keeps_its_bodies() {
    let text = format!("fn f(gen: u8) {{\n{}}}\n", "    gen + 1;\n".repeat(2001));
    assert_eq!(heavy(&[&text]), 1);
}

#[test]
fn a_body_that_calls_only_standard_names_is_a_candidate_once_the_project_takes_one() {
    let body = calling("assert", "x", 1);
    let own = "macro_rules! assert {\n    ($x:expr) => {};\n}\n";
    assert_eq!(heavy(&[&body]), 0);
    assert_eq!(heavy(&[own, &body]), 1);
    assert_eq!(heavy(&["use crate::mine as assert;\n", &body]), 1);
    assert_eq!(heavy(&[own, "fn f() {}\n"]), 0, "a body without a macro call");
    let kept = |text: &str| surface::Read::decode(&surface::read(text).encode()).expect("a kept read");
    let restored = Surfaces::new(vec![("a.rs".into(), kept(own)), ("b.rs".into(), kept(&body))], &BTreeMap::new(), "std");
    assert_eq!(restored.of("a.rs", &surface::Marks::default()), surfaces(&[("a.rs", own), ("b.rs", &body)]).of("a.rs", &surface::Marks::default()));
    let body = &restored.heavy()["b.rs"];
    assert!(body.mentions(body.starts[0], "anything"), "no names are kept for such a body");
    assert!(!surface::read("fn f() {}\n").encode().contains("\"b\""), "a file without bodies or macros keeps no field");
}

#[test]
fn a_variable_used_where_it_is_bound_is_repeated_once_for_each_use() {
    let each = "macro_rules! all {\n    ($($x:expr),*) => {\n        $( ok &= $x; )*\n    };\n}\n";
    let given = |count: usize| calling("all", &vec!["1"; count].join(", "), 1);
    assert_eq!(heavy(&[each, &given(300)]), 0, "300 literals, not 300 for each repetition");
    assert_eq!(heavy(&[each, &given(2001)]), 1);
    let crossed = "macro_rules! all {\n    ($x:expr; $($y:tt),*) => {\n        $( ok &= $x; )*\n    };\n}\n";
    let many = format!("1; {}", vec!["a"; 1100].join(", "));
    assert_eq!(heavy(&[crossed, &calling("all", &many, 1)]), 1, "a variable bound outside is repeated");
}

#[test]
fn a_macro_that_cannot_be_bounded_makes_the_body_a_candidate() {
    let little = calling("go", "a", 1);
    assert_eq!(heavy(&["macro_rules! go {\n    ($x:tt) => {\n        go!($x)\n    };\n}\n", &little]), 1, "recursion");
    assert_eq!(heavy(&["macro_rules! go {\n    ($m:ident) => {\n        $m!(1)\n    };\n}\n", &little]), 1, "a macro passed by name");
    assert_eq!(heavy(&[&calling("include", "\"a.rs\"", 1)]), 1);
    let named = "macro_rules! define {\n    ($n:ident) => {\n        macro_rules! $n {\n            () => {};\n        }\n    };\n}\n";
    assert_eq!(heavy(&[named, &little]), 1, "any unknown name can be one that a macro defines");
    assert_eq!(heavy(&[named, &calling("println", "\"a\"", 1)]), 0, "but not one of the standard library");
}

#[test]
fn a_macro_is_found_by_the_name_an_import_gives_it_and_in_a_token_tree() {
    let user = format!("use crate::sum as total;\n{}", calling("total", "a", 50));
    assert_eq!(heavy(&[&many_sums("sum"), &user]), 1);
    assert_eq!(heavy(&[&user]), 0);
    let inside = format!("wrap! {{\n{SUM}}}\n");
    assert_eq!(heavy(&[&inside, &calling("sum", "a", 2001)]), 1);
    let wrapped = format!("wrap! {{\n{}}}\n", many_sums("sum"));
    assert_eq!(heavy(&[&wrapped, &calling("sum", "a", 50)]), 1);
    let second = "macro two($x:expr) {\n    $x + 1 + 1\n}\n";
    assert_eq!(heavy(&[second, &calling("two", "a", 1001)]), 1, "a macro 2.0 definition");
}

#[test]
fn the_operators_of_a_token_tree_are_read_as_the_lexer_would() {
    let written = |line: &str, times: usize| heavy(&[&calling("m", &line.repeat(times), 1)]);
    assert_eq!(written("a <<= 1; ", 2001), 1);
    assert_eq!(written("a << 1; ", 1998), 0, "a pair is one operation");
    assert_eq!(written("a = 1, b => 1, c -> 1; ", 2000), 0, "no operation");
    assert_eq!(written("|a| a + 1; ", 224), 1, "two bars are a closure");
}

#[test]
fn a_read_kept_as_text_gives_the_same_bodies() {
    let text = format!("use a::b as c;\n{SUM}macro_rules! all {{\n    ($($x:expr),*) => {{ $( $x + 1; )* }};\n}}\n{}", calling("sum", "all!(1, 2)", 2001));
    let kept = surface::Read::decode(&surface::read(&text).encode()).expect("a kept read");
    let restored = Surfaces::new(vec![("a.rs".into(), kept)], &BTreeMap::new(), "std");
    let fresh = surfaces(&[("a.rs", &text)]);
    assert_eq!(fresh.heavy()["a.rs"].starts, restored.heavy()["a.rs"].starts);
    assert_eq!(fresh.of("a.rs", &surface::Marks::default()), restored.of("a.rs", &surface::Marks::default()));
    for heavy in [&fresh.heavy()["a.rs"], &restored.heavy()["a.rs"]] {
        assert!(heavy.mentions(heavy.starts[0], "sum") && !heavy.mentions(heavy.starts[0], "nothing"));
    }
}
