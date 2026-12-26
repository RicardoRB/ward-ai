//! `no-value-for-parameter` knows only the module-level functions whose decorators keep their
//! signature.
use super::common::lines;

fn reported(source: &str) -> Vec<usize> {
    lines("no-value-for-parameter", source)
}

#[test]
fn a_function_with_a_signature_keeping_decorator_is_checked() {
    let source = "from functools import lru_cache


@lru_cache
def f(a):
    return a


f()
";
    assert_eq!(reported(source), [9]);
}

#[test]
fn a_pytest_mark_keeps_the_signature() {
    let source = "import pytest


@pytest.mark.skip
def f(a):
    return a


f()
";
    assert_eq!(reported(source), [9]);
}

#[test]
fn a_decorator_that_may_change_the_signature_hides_the_function() {
    let source = "from unknown import wrap


@wrap
def f(a):
    return a


f()
";
    assert!(reported(source).is_empty());
}

#[test]
fn a_method_is_no_module_level_function() {
    let source = "class C:
    def m(self, a):
        return a


m()
";
    assert!(reported(source).is_empty());
}

#[test]
fn a_nested_function_is_no_module_level_function() {
    let source = "def outer():
    def inner(a):
        return a
    return inner


inner()
";
    assert!(reported(source).is_empty());
}

#[test]
fn a_command_decorator_of_an_unknown_object_keeps_the_signature() {
    let source = "app = make_app()


@app.command()
def f(a):
    return a


f()
";
    assert_eq!(reported(source), [9]);
}

#[test]
fn a_decorator_of_a_built_object_that_makes_no_command_keeps_the_signature() {
    let source = "import typer

app = typer.Typer()


@app.callback_of_nothing
def f(a):
    return a


f()
";
    assert_eq!(reported(source), [11]);
}

#[test]
fn a_command_decorator_of_a_built_object_hides_the_function() {
    let source = "import typer

app = typer.Typer()


@app.command()
def f(a):
    return a


f()
";
    assert!(reported(source).is_empty());
}
