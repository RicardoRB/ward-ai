#![forbid(unsafe_code)]

use ward_lang_python::domain::checks::magic_number;
use ward_analysis_api::domain::ir::SourceUnit;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_frontend::infrastructure::python::PythonFrontend;

fn found_in(path: &str, source: &str) -> Vec<String> {
    let tree = PythonFrontend::shape_text(source).expect("the snippet parses");
    let unit = SourceUnit::new(path, AnalysisLanguage::Python, source).expect("a unit");
    magic_number(&tree, &unit).into_iter().map(|hit| hit.value).collect()
}

fn found(source: &str) -> Vec<String> {
    found_in("module.py", source)
}

#[test]
fn reports_call_arguments_positional_and_keyword() {
    assert_eq!(found("client.create(budget_tokens=4000)\nsleep(30)\n"), ["4000", "30"]);
}

#[test]
fn reports_dict_values_but_not_keys() {
    assert_eq!(found("table = {200: 'ok', 'limit': 8}\n"), ["8"]);
}

#[test]
fn reports_arithmetic_and_augmented_assignment() {
    assert_eq!(found("a = x * 60 + 3.5\nx += 9\ny //= 7\n"), ["60", "3.5", "9", "7"]);
    assert_eq!(found("m = x & 0xFF\nn = 1 << 12\nk |= 64\n"), Vec::<String>::new());
}

#[test]
fn reports_comparisons() {
    assert_eq!(found("ok = size > 10 or size == 2 or size < 100\n"), ["10"]);
    assert_eq!(found("ok = code in (200, 404)\n"), ["200", "404"]);
}

#[test]
fn leaves_arity_checks_of_a_length_alone_but_not_larger_limits() {
    assert_eq!(found("if len(rv) == 3:\n    pass\nok = 4 > len(t)\n"), Vec::<String>::new());
    assert_eq!(found("ok = len(email) > 320\nbig = len(t) == 3 * k\n"), ["320", "3"]);
}

#[test]
fn a_negative_number_is_reported_once_with_its_sign() {
    assert_eq!(found("f(-5)\nf(-1)\nx = y * -7\n"), ["-5", "-7"]);
}

#[test]
fn ignores_the_allowed_values_in_every_spelling() {
    assert_eq!(found("f(0, 1, 2, 100, 0.0, 1.0, 2.0, 100.0, 0x1, 1_0_0, -1, -1.0)\n"), Vec::<String>::new());
    assert_eq!(found("f(0x10, 1e3, 0b101, 2j, -2)\n"), ["0x10", "1e3", "0b101", "2j", "-2"]);
}

#[test]
fn leaves_the_value_of_a_constant_alone() {
    let source = "MAX = 5\nTIMEOUT = 30 * 60\nLIMIT: int = 10 + 1\n_CAP = f(9)\nclass A:\n    SIZE = 4 * 8\n    other = f(3)\n";
    assert_eq!(found(source), Vec::<String>::new());
    assert_eq!(found("limit = f(5)\n"), ["5"]);
    assert_eq!(found("def f():\n    MAX = g(5)\n    return MAX\n"), ["5"]);
    assert_eq!(found("limit = 5 * 4\n"), ["5", "4"]);
}

#[test]
fn leaves_class_attribute_values_alone_but_not_method_locals() {
    assert_eq!(found("class M:\n    x = foo(5)\n    y: int = Field(None, ge=7)\n"), Vec::<String>::new());
    assert_eq!(found("class M:\n    def f(self):\n        x = foo(5)\n"), ["5"]);
    assert_eq!(found("def f():\n    class M:\n        x = foo(5)\n"), Vec::<String>::new());
}

#[test]
fn leaves_size_keywords_alone_but_not_other_keywords() {
    assert_eq!(found("c = Col(String(length=128), max_length=36, decimal_places=2, max_digits=9)\n"), Vec::<String>::new());
    assert_eq!(found("f(budget_tokens=4000, timeout=3, per_page=50, status=409, port=4000)\n"), ["4000", "3", "50", "409", "4000"]);
}

#[test]
fn leaves_defaults_decorators_and_hash_alone() {
    let source = "def f(a=10, *, b=20): pass\nc = lambda q=30: q\n@lru_cache(maxsize=128)\ndef g(): pass\nclass K:\n    def __hash__(self):\n        return hash(self.a) * 31\n";
    assert_eq!(found(source), Vec::<String>::new());
}

#[test]
fn leaves_subscripts_slices_and_literal_types_alone() {
    assert_eq!(found("a = x[3]\nb = s[:10]\nc: Literal[7] = y\n"), Vec::<String>::new());
}

#[test]
fn leaves_the_radix_and_version_checks_alone() {
    assert_eq!(found("n = int(s, 16)\nok = sys.version_info >= (3, 10)\n"), Vec::<String>::new());
    assert_eq!(found("n = float(s, 16)\n"), ["16"]);
}

#[test]
fn leaves_test_code_alone() {
    let source = "def test_it():\n    assert f(7) == 9\n";
    assert_eq!(found(source), Vec::<String>::new());
    assert_eq!(found("def testCase():\n    f(7)\n"), Vec::<String>::new());
    assert_eq!(found("class TestThing:\n    def check(self):\n        f(7)\n"), Vec::<String>::new());
    assert_eq!(found("def tester():\n    f(7)\n"), ["7"]);
    for path in ["tests/util.py", "pkg/test/util.py", "test_util.py", "util_test.py", "pkg/conftest.py"] {
        assert_eq!(found_in(path, "f(7)\n"), Vec::<String>::new(), "{path}");
    }
    assert_eq!(found_in("pkg/contest.py", "f(7)\n"), ["7"]);
}

#[test]
fn leaves_strings_and_comments_alone() {
    assert_eq!(found("# f(7)\ns = 'f(7) > 9'\n"), Vec::<String>::new());
}
