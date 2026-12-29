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

#[test]
fn a_unary_plus_or_tilde_keeps_the_role_of_its_number() {
    assert_eq!(found("f(+5)\nf(~7)\n"), ["5", "7"]);
}

#[test]
fn a_digit_compared_with_something_other_than_a_length_is_reported() {
    let source = "a = n > 5\nb = 5 < n\nc = size(rv) == 3\nd = x.len() == 4\ne = len.count == 6\nf = len[k] == 8\n";
    assert_eq!(found(source), ["5", "5", "3", "4", "6", "8"]);
}

#[test]
fn a_dict_key_is_left_alone_inside_a_call_and_a_set_element_is_not() {
    assert_eq!(found("f({5: 'a'})\nf({7, 9})\n"), ["7", "9"]);
}

#[test]
fn a_number_in_an_assignment_target_inside_a_class_is_reported() {
    assert_eq!(found("class A:\n    registry[f(3)] = 1\n"), ["3"]);
}

#[test]
fn only_a_name_written_in_capitals_makes_a_constant() {
    assert_eq!(found("Limit = f(5)\n_ = f(5)\nLIMIT2 = f(5)\n"), ["5", "5"]);
}

#[test]
fn a_float_next_to_an_allowed_value_is_not_that_value() {
    assert_eq!(found("f(1.0000000000000002)\n"), ["1.0000000000000002"]);
}

/// A function that holds `size = len(rv)`, runs `body` and compares `size == 3`.
fn after(body: &str) -> Vec<String> {
    found(&format!("def f(rv):\n    size = len(rv)\n{body}    return size == 3\n"))
}

#[test]
fn leaves_a_local_that_only_holds_a_length_alone() {
    assert_eq!(after(""), Vec::<String>::new());
    let source = "def f(rv):\n    a = size = len(rv)\n    b: int = len(rv)\n    return 3 != size and b <= 4\n";
    assert_eq!(found(source), Vec::<String>::new());
    assert_eq!(found("async def f(rv):\n    size = len(rv)\n    return size >= 3\n"), Vec::<String>::new());
    assert_eq!(found("ok = (size := len(rv)) == 3\n"), Vec::<String>::new());
}

#[test]
fn leaves_a_local_alone_when_the_name_is_only_read_or_is_part_of_another_target() {
    let body = "    del size\n    self.size = None\n    rv[size] = rv\n    g(size=rv, *size)\n    size: int\n";
    assert_eq!(after(body), Vec::<String>::new());
}

#[test]
fn reports_a_local_that_something_else_also_binds() {
    let bodies = [
        "    size = rv\n",
        "    size: int = rv\n",
        "    size += 1\n",
        "    size, b = rv\n",
        "    [b, *size] = rv\n",
        "    (size) = rv\n",
        "    for size in rv:\n        pass\n",
        "    for a, *size in rv:\n        pass\n",
        "    with rv as size:\n        pass\n",
        "    with rv as (a, size):\n        pass\n",
        "    try:\n        pass\n    except E as size:\n        pass\n",
        "    g(size := rv)\n",
        "    g([size for size in rv])\n",
        "    g([(size := x) for x in rv])\n",
        "    g(lambda *size: 0)\n",
        "    g(lambda **size: 0)\n",
        "    import size\n",
        "    import size.sub\n",
        "    import os as size\n",
        "    from os import size\n",
        "    from os import sep as size\n",
        "    def size():\n        pass\n",
        "    class size:\n        pass\n",
        "    def g(a, *, size=None):\n        pass\n",
        "    def g(*size: int):\n        pass\n",
        "    def g[size](a):\n        pass\n",
        "    type size = int\n",
        "    match rv:\n        case size:\n            pass\n",
        "    match rv:\n        case [a, *size]:\n            pass\n",
        "    match rv:\n        case Point(x=size):\n            pass\n",
        "    match rv:\n        case {'a': 1, **size}:\n            pass\n",
        "    match rv:\n        case [a] as size:\n            pass\n",
        "    global size\n",
    ];
    for body in bodies {
        assert_eq!(after(body), ["3"], "{body}");
    }
}

#[test]
fn reports_a_local_whose_only_assignment_is_not_a_length_in_the_function() {
    let values = ["len(rv) - 1", "len(rv) or 3", "len(rv),", "count(rv)", "x.len(rv)", "len"];
    for value in values {
        let source = format!("def f(rv):\n    size = {value}\n    return size == 3\n");
        assert_eq!(found(&source), ["3"], "{value}");
    }
    assert_eq!(found("size = len(rv)\nok = size == 3\n"), ["3"]);
    assert_eq!(found("class A:\n    size = len(rv)\n    if size == 3:\n        pass\n"), ["3"]);
    assert_eq!(found("def f(rv):\n    size = len(rv)\n    class A:\n        if size == 3:\n            pass\n"), ["3"]);
    assert_eq!(found("def f(rv):\n    def g():\n        size = len(rv)\n    return size == 3\n"), ["3"]);
}
