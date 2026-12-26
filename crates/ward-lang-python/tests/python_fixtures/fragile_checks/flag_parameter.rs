use super::super::common::lines as rule_lines;

fn lines(source: &str) -> Vec<usize> {
    rule_lines("flag-parameter-only-selects-branch", source)
}

#[test]
fn a_flag_that_only_tests_a_branch_and_is_passed_as_a_literal_is_reported() {
    assert_eq!(lines("def f(a, flag):\n    if flag:\n        return a\n    return 0\nf(1, True)\n"), [1]);
    assert_eq!(lines("def f(flag):\n    if flag:\n        return 1\n    return 0\nf(True)\n"), [1]);
    assert_eq!(lines("def f(flag):\n    if flag:\n        return 1\n    return 0\nf(flag=False)\n"), [1]);
}

#[test]
fn the_literal_must_reach_the_parameter_by_its_position() {
    let def = "def f(a, b, flag):\n    if flag:\n        return a\n    return b\n";
    assert_eq!(lines(&format!("{def}f(1, 2, True)\n")), [1]);
    assert!(lines(&format!("{def}f(True, 2, 3)\n")).is_empty());
    assert!(lines(&format!("{def}f(1, True, 3)\n")).is_empty());
    assert!(lines(&format!("{def}f(1, 2, x)\n")).is_empty());
    assert!(lines(&format!("{def}f(1, 2)\n")).is_empty());
}

#[test]
fn a_keyword_only_flag_is_passed_by_keyword_and_the_star_name_is_no_flag() {
    let star = "def f(\n    *args,\n    flag,\n):\n    if args:\n        pass\n    if flag:\n        pass\n";
    assert_eq!(lines(&format!("{star}f(args=True, flag=True)\n")), [3]);
    assert!(lines(&format!("{star}f(1, True)\n")).is_empty());
    let bare = "def f(\n    a,\n    *,\n    flag,\n):\n    if flag:\n        return a\n    return 0\n";
    assert_eq!(lines(&format!("{bare}f(1, flag=True)\n")), [4]);
    let double = "def f(\n    **options,\n    flag=False,\n):\n    if options:\n        pass\n    if flag:\n        pass\n";
    assert_eq!(lines(&format!("{double}f(options=True, flag=True)\n")), [3]);
}

#[test]
fn the_default_and_the_annotation_of_the_flag_must_allow_a_boolean() {
    let body = "    if flag:\n        return 1\n    return 0\n";
    assert_eq!(lines(&format!("def f(flag=False):\n{body}f(True)\n")), [1]);
    assert_eq!(lines(&format!("def f(flag: bool = True):\n{body}f(True)\n")), [1]);
    assert_eq!(lines(&format!("def f(flag, other):\n{body}f(True, 1)\n")), [1]);
    assert!(lines(&format!("def f(flag=None):\n{body}f(True)\n")).is_empty());
    assert!(lines(&format!("def f(flag=3):\n{body}f(True)\n")).is_empty());
    assert!(lines(&format!("def f(flag: int):\n{body}f(True)\n")).is_empty());
}

#[test]
fn a_name_that_is_an_attribute_or_a_call_keyword_is_no_use_of_the_parameter() {
    let call = |body: &str| format!("def f(flag):\n    if flag:\n        pass\n{body}f(True)\n");
    assert_eq!(lines(&call("    return o.flag\n")), [1]);
    assert!(lines(&call("    return g(x=flag)\n")).is_empty());
    assert!(lines(&call("    return flag.real\n")).is_empty());
    assert!(lines(&call("    return g(flag)\n")).is_empty());
    assert_eq!(lines(&call("    return g(flag=1)\n")), [1]);
    assert!(lines(&call("    return g(flag=flag.real)\n")).is_empty());
    assert!(lines(&call("    return g(x=flag)\n    g(flag=1)\n")).is_empty());
    assert!(lines(&call("    return g(**flag)\n")).is_empty());
}

#[test]
fn every_use_must_be_the_whole_test_of_an_if_or_a_conditional() {
    let run = |body: &str| lines(&format!("def f(flag, x):\n{body}f(True, 1)\n"));
    assert_eq!(run("    if flag:\n        return 1\n    return 0\n"), [1]);
    assert_eq!(run("    if x:\n        return 1\n    elif flag:\n        return 2\n    return 0\n"), [1]);
    assert_eq!(run("    if not flag:\n        return 1\n    return 0\n"), [1]);
    assert_eq!(run("    return 1 if flag else 2\n"), [1]);
    assert!(run("    if flag and x:\n        return 1\n    return 0\n").is_empty());
    assert!(run("    if flag(x):\n        return 1\n    return 0\n").is_empty());
    assert!(run("    if x:\n        return flag\n    return 0\n").is_empty());
    assert!(run("    return flag if x else 2\n").is_empty());
    assert!(run("    return 1 if x else flag\n").is_empty());
    assert!(run("    if x: flag\n    return 0\n").is_empty());
    assert!(run("    return 0\n").is_empty());
}

#[test]
fn a_method_is_called_through_an_attribute_that_binds_self() {
    let class = "class C:\n    def m(self, flag):\n        if flag:\n            return 1\n        return 0\n";
    assert_eq!(lines(&format!("{class}C().m(True)\n")), [2]);
    assert!(lines(&format!("{class}m(True)\n")).is_empty());
    assert!(lines(&format!("{class}C().m(self=True)\n")).is_empty());
    assert!(lines(&format!("{class}f(m)(True)\n")).is_empty());
}

#[test]
fn a_call_that_is_not_a_plain_call_of_the_function_does_not_count() {
    let def = "def f(flag):\n    if flag:\n        return 1\n    return 0\n";
    assert!(lines(&format!("{def}f[True]\n")).is_empty());
    assert!(lines(&format!("{def}f(flag := True)\n")).is_empty());
    assert!(lines(&format!("{def}f(x)\n")).is_empty());
    assert!(lines(&format!("{def}g(True)\n")).is_empty());
}

#[test]
fn a_decorator_other_than_staticmethod_or_classmethod_hides_how_the_function_is_called() {
    let method = |decorator: &str, signature: &str| {
        format!("class C:\n    {decorator}\n    def m({signature}):\n        if flag:\n            return 1\n        return 0\nC.m(True)\n")
    };
    assert_eq!(lines(&method("@staticmethod", "flag")), [3]);
    assert_eq!(lines(&method("@classmethod", "cls, flag")), [3]);
    assert!(lines(&method("@classmethod", "flag")).is_empty());
    assert!(lines(&method("@staticmethod", "self, flag")).is_empty());
    assert!(lines(&method("@cache", "flag")).is_empty());
    assert!(lines(&method("@property", "flag")).is_empty());
    let cached = "class C:\n    @cache\n    def m(self, flag):\n        if flag:\n            return 1\n        return 0\nC().m(True)\n";
    assert!(lines(cached).is_empty());
    let stacked = "class C:\n    @staticmethod\n    @cache\n    def m(flag):\n        if flag:\n            return 1\n        return 0\nC.m(True)\n";
    assert!(lines(stacked).is_empty());
    let in_class = |signature: &str, call: &str| {
        format!("class C:\n    @classmethod\n    def m({signature}):\n        if flag:\n            return 1\n        return 0\n{call}\n")
    };
    assert_eq!(lines(&in_class("cls, flag", "C.m(True)")), [3]);
    assert!(lines(&in_class("cls, flag", "C.m(cls=True)")).is_empty());
}

#[test]
fn a_one_line_if_or_else_body_that_ends_the_file_is_no_test_of_the_flag() {
    let call = "f(True, 1)\n";
    assert!(lines(&format!("{call}def f(flag, x):\n    if x: flag")).is_empty());
    assert!(lines(&format!("{call}def f(flag, x):\n    if x:\n        pass\n    else: flag")).is_empty());
    assert!(lines(&format!("{call}def f(flag, x):\n    if x:\n        pass\n    elif x: flag")).is_empty());
    assert_eq!(lines(&format!("{call}def f(flag, x):\n    if flag: x")), [2]);
}
