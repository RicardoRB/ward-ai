//! The flow helpers that read fixed values and plain patterns, through the rules that use them.

use super::common::lines;

const REDIRECT_HEAD: &str = "from flask import request, redirect\n";
const PATH_HEAD: &str = "import re\nfrom flask import request, send_file\n";

fn redirect(body: &str) -> Vec<usize> {
    lines("untrusted-redirect", &format!("{REDIRECT_HEAD}{body}"))
}

fn lookup(helpers: &str, expression: &str) -> Vec<usize> {
    redirect(&format!("{helpers}def go():\n    n = request.args.get('n')\n    return redirect({expression})\n"))
}

fn path(body: &str) -> Vec<usize> {
    lines("path-injection", &format!("{PATH_HEAD}{body}"))
}

fn matched(setup: &str, test: &str) -> Vec<usize> {
    path(&format!("{setup}def go():\n    n = request.args.get('n')\n    if {test}:\n        return send_file(n)\n"))
}

#[test]
fn a_get_on_a_fixed_collection_with_no_default_or_a_literal_default_gives_a_fixed_value() {
    let table = "TABLE = {'a': '/x'}\n";
    assert!(lookup(table, "TABLE.get(n)").is_empty());
    assert!(lookup(table, "TABLE.get(n, '/y')").is_empty());
}

#[test]
fn a_get_on_a_fixed_collection_with_a_default_that_is_a_name_keeps_the_flow_of_the_default() {
    let table = "TABLE = {'a': '/x'}\n";
    assert!(!lookup(table, "TABLE.get(n, n)").is_empty());
    assert!(!lookup(table, "TABLE.get('a', n)").is_empty());
}

#[test]
fn a_get_on_a_name_that_is_not_a_fixed_collection_keeps_the_flow_of_the_key() {
    assert!(!lookup("TABLE = load()\n", "TABLE.get(n)").is_empty());
    assert!(!lookup("TABLE = {'a': '/x'}\nTABLE = load()\n", "TABLE.get(n)").is_empty());
}

#[test]
fn a_lookup_in_a_function_that_returns_a_fixed_collection_gives_a_fixed_value() {
    let helper = "def table():\n    return {'a': '/x'}\n";
    assert!(lookup(helper, "table()[n]").is_empty());
    assert!(lookup(helper, "table().get(n)").is_empty());
}

#[test]
fn a_decorated_function_that_returns_a_fixed_collection_is_read_like_a_plain_one() {
    let helper = "import functools\n@functools.cache\ndef table():\n    return {'a': '/x'}\n";
    assert!(lookup(helper, "table().get(n)").is_empty());
}

#[test]
fn a_function_that_returns_what_it_is_given_gives_no_fixed_value() {
    let helper = "def table(v):\n    return v\n";
    assert!(!lookup(helper, "table().get(n)").is_empty());
}

#[test]
fn one_return_that_is_not_fixed_makes_the_function_give_no_fixed_value() {
    let helper = "def table(v):\n    if v:\n        return {'a': '/x'}\n    return v\n";
    assert!(!lookup(helper, "table().get(n)").is_empty());
}

#[test]
fn the_returns_of_a_function_inside_the_function_are_not_its_own() {
    let helper = "def table():\n    def inner():\n        return load()\n    return {'a': '/x'}\n";
    assert!(lookup(helper, "table().get(n)").is_empty());
    let methods = "def table():\n    class Inner:\n        def get(self):\n            return load()\n    return {'a': '/x'}\n";
    assert!(lookup(methods, "table().get(n)").is_empty());
    let lambdas = "def table():\n    pick = lambda v: v\n    return {'a': '/x'}\n";
    assert!(lookup(lambdas, "table().get(n)").is_empty());
}

#[test]
fn a_function_that_returns_a_configuration_key_or_a_fixed_name_gives_a_fixed_value() {
    let key = "import settings\ndef table():\n    return settings.FILES['a']\n";
    assert!(lookup(key, "table().get(n)").is_empty());
    let name = "ALLOWED = ('a', 'b')\ndef table():\n    return ALLOWED\n";
    assert!(lookup(name, "table()[n]").is_empty());
}

#[test]
fn a_parameter_or_a_local_of_the_function_is_no_fixed_name() {
    let parameter = "ALLOWED = ('a', 'b')\ndef table(ALLOWED):\n    return ALLOWED\n";
    assert!(!lookup(parameter, "table().get(n)").is_empty());
    let local = "def table():\n    ALLOWED = load()\n    return ALLOWED\n";
    assert!(!lookup(local, "table().get(n)").is_empty());
}

#[test]
fn a_value_matched_in_full_by_a_pattern_with_no_separator_reaches_the_path() {
    assert!(matched("", "re.fullmatch(r'[a-z]+', n)").is_empty());
    assert!(matched("", "re.fullmatch('[a-z]+', n)").is_empty());
}

#[test]
fn a_value_matched_by_a_pattern_that_admits_a_dot_or_a_backslash_still_reaches_the_path() {
    assert!(!matched("", "re.fullmatch(r'[a-z.]+', n)").is_empty());
    assert!(!matched("", "re.fullmatch('\\\\d+', n)").is_empty());
    assert!(!matched("", "re.fullmatch(r'(?P<x>[a-z]+)', n)").is_empty());
}

#[test]
fn a_fullmatch_of_a_module_that_is_not_re_is_no_check() {
    let source = "import regex as re\nfrom flask import request, send_file\ndef go():\n    n = request.args.get('n')\n    if re.fullmatch(r'[a-z]+', n):\n        return send_file(n)\n";
    assert!(!lines("path-injection", source).is_empty());
}

#[test]
fn a_pattern_compiled_once_at_the_top_checks_the_value_like_the_text_of_the_pattern() {
    assert!(matched("NAME = re.compile(r'[a-z]+')\n", "NAME.fullmatch(n)").is_empty());
    assert!(matched("NAME = re.compile(r'[a-z]+', re.I)\n", "NAME.fullmatch(n)").is_empty());
    assert!(matched("COUNT = 1\nNAME = re.compile(r'[a-z]+')\n", "NAME.fullmatch(n)").is_empty());
}

#[test]
fn a_compiled_pattern_that_is_not_plain_or_is_bound_twice_is_no_check() {
    assert!(!matched("NAME = re.compile(r'[a-z.]+')\n", "NAME.fullmatch(n)").is_empty());
    assert!(!matched("NAME = re.compile(r'[a-z]+')\nNAME = other()\n", "NAME.fullmatch(n)").is_empty());
    assert!(!matched("NAME = re.compile(r'[a-z]+' + other)\n", "NAME.fullmatch(n)").is_empty());
}

#[test]
fn a_short_assignment_beside_the_imports_of_re_is_read_without_failing() {
    assert!(path("A = 1\nB = x\nC = re\nD = (1)\n").is_empty());
    assert!(path("D = re.compile\nE = re.compile()\n").is_empty());
}

#[test]
fn a_call_of_fullmatch_imported_from_re_checks_the_value_and_one_imported_from_elsewhere_does_not() {
    let call = "    n = request.args.get('n')\n    if fullmatch(r'[a-z]+', n):\n        return send_file(n)\n";
    let from = |import: &str| lines("path-injection", &format!("{PATH_HEAD}{import}\ndef go():\n{call}"));
    assert!(from("from re import fullmatch").is_empty());
    assert!(!from("from mylib import fullmatch").is_empty());
    assert!(!from("from re import match as fullmatch").is_empty());
}
