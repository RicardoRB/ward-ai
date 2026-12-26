//! `possibly-used-before-assignment` and the names a tuple assignment binds together: a read under
//! an `if` on the partner name is safe only while every handler resets that partner.
use super::common::lines;

fn reported(source: &str) -> Vec<usize> {
    lines("possibly-used-before-assignment", source)
}

#[test]
fn a_handler_that_binds_the_name_again_does_not_make_the_partner_a_guard() {
    let source = "def f(value):
    try:
        name, secret = value.split(':')
    except ValueError:
        name = None
        secret = 1
    except OSError:
        name = None
    if name is not None:
        return secret
    return None
";
    assert_eq!(reported(source), [10]);
}

#[test]
fn a_handler_that_only_resets_the_partner_guards_the_read() {
    let source = "def f(value):
    try:
        name, secret = value.split(':')
    except ValueError:
        name = None
    if name is not None:
        return secret
    return None
";
    assert!(reported(source).is_empty());
}

#[test]
fn an_else_block_is_not_a_handler_of_the_guard() {
    let source = "def f(value):
    try:
        name, secret = value.split(':')
    except ValueError:
        name = None
    else:
        print(1)
    if name is not None:
        return secret
    return None
";
    assert!(reported(source).is_empty());
}

#[test]
fn a_guard_that_starts_before_the_try_does_not_cover_a_read_after_it() {
    let source = "def f(value, name):
    if name is not None:
        try:
            name, secret = value.split(':')
        except ValueError:
            name = None
        return secret
    return None
";
    assert_eq!(reported(source), [7]);
}

#[test]
fn a_guard_that_ends_after_the_read_does_not_cover_it() {
    let source = "def f(value):
    try:
        name, secret = value.split(':')
    except ValueError:
        name = None
    print(secret)
    if name is not None:
        return secret
    return None
";
    assert_eq!(reported(source), [6]);
}
