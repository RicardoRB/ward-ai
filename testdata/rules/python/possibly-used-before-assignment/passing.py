def f(flag):
    if flag:
        result = 1
    else:
        result = 2
    return result
try:
    import json
except ImportError:
    json = None
print(json)


from flask import abort
import sys


def view(a, b):
    if a:
        x = 1
    elif b:
        x = 2
    else:
        abort(404)
    return x


def stop(a):
    if a:
        y = 1
    else:
        sys.exit(1)
    return y


import os
import typing as t
from typing import Never, NoReturn


def bail(msg) -> NoReturn:
    raise RuntimeError(msg)


def bail_never(msg) -> Never:
    raise RuntimeError(msg)


def bail_qualified(msg) -> t.NoReturn:
    raise RuntimeError(msg)


def uses_local_no_return(kind):
    if kind == 1:
        value = 1
    else:
        bail("bad kind")
    return value


def uses_never(kind):
    if kind == 1:
        value = 1
    else:
        bail_never("bad kind")
    return value


def uses_qualified(kind):
    if kind == 1:
        value = 1
    else:
        bail_qualified("bad kind")
    return value


def uses_os_exit(kind):
    if kind == 1:
        value = 1
    else:
        os._exit(2)
    return value


def uses_assert_false(kind):
    if kind == 1:
        value = 1
    else:
        assert False, "bad kind"
    return value


def uses_assert_zero(kind):
    if kind == 1:
        value = 1
    else:
        assert 0
    return value


import ast
import enum


class Shade(enum.Enum):
    RED = 1


def dotted_class_pattern(nodes):
    for node in nodes:
        match node:
            case ast.Expr(value=ast.Constant()):
                pass
            case _:
                break
    if isinstance(nodes, ast.Module):
        pass


def dotted_value_pattern(shade):
    match shade:
        case Shade.RED:
            pass
        case _:
            return
    return Shade.RED


class Point:
    pass


def capture_branches(value):
    match value:
        case Point(x=px) as whole:
            return px, whole
        case [first, *rest]:
            return first, rest
        case {"key": item}:
            return item
        case other:
            return other


import unittest
import pytest
from unittest import TestCase as Case
from pytest import skip as pytest_skip


class FailsInTestCase(unittest.TestCase):
    def test_fail(self):
        try:
            value = int("1")
        except ValueError:
            self.fail("bad")
        self.assertEqual(value, 1)

    def test_skip(self, kind):
        if kind == 1:
            value = 1
        else:
            self.skipTest("bad kind")
        return value


class AliasedTestCase(Case):
    def test_fail(self, kind):
        if kind == 1:
            value = 1
        else:
            self.fail("bad kind")
        return value


class DerivedTestCase(FailsInTestCase):
    def test_again(self, kind):
        if kind == 1:
            value = 1
        else:
            self.fail("bad kind")
        return value


def fails_through_pytest(kind):
    if kind == 1:
        value = 1
    else:
        pytest.fail("bad kind")
    return value


def skips_through_pytest(kind):
    if kind == 1:
        value = 1
    else:
        pytest_skip("bad kind")
    return value


def exits_through_pytest(kind):
    if kind == 1:
        value = 1
    else:
        pytest.exit("bad kind")
    return value


def regenerate(model):
    previous = True
    while previous is not None:
        value = make()
        previous = model.get(value)
    return value


def repeated_test(ready, items):
    if ready:
        first = items[0]
    if ready:
        return first
    return None


def two_sources(ready, other, get):
    if other:
        user = get()
    if ready:
        user = get()
    if ready:
        return user
    return None


def last_of_filled_list():
    routes = ["/a", "/b"]
    for route in routes:
        print(route)
    return route


def handlers_return(store, key):
    try:
        token = store.read(key)
    except KeyError:
        return None
    except OSError:
        return None
    return token.strip()


def handlers_return_with_cleanup(store, key):
    try:
        token = store.read(key)
    except KeyError:
        return None
    except OSError:
        return None
    finally:
        store.close()
    return token.strip()


def handlers_raise(store, key):
    try:
        token = store.read(key)
    except KeyError as error:
        raise ValueError(key) from error
    finally:
        store.close()
    return token


def handlers_continue(store, keys):
    for key in keys:
        try:
            token = store.read(key)
        except KeyError:
            continue
        finally:
            store.close()
        print(token)


def handlers_mix_exits(store, keys):
    for key in keys:
        try:
            token = store.read(key)
        except KeyError:
            continue
        except OSError:
            return None
        print(token)


def handlers_leave_after_if_else(store, key, flag):
    try:
        if flag:
            token = store.read(key)
        else:
            token = store.other(key)
    except KeyError:
        return None
    finally:
        store.close()
    return token


def handlers_leave_after_with(store, key):
    try:
        with store.open(key) as handle:
            token = handle.read()
    except KeyError:
        return None
    finally:
        store.close()
    return token


def handlers_leave_after_elif_chain(store, key, mode):
    try:
        if mode == 1:
            token = store.one(key)
        elif mode == 2:
            token = store.two(key)
        else:
            raise ValueError(mode)
    except KeyError:
        return None
    finally:
        store.close()
    return token


def handlers_continue_after_if_else(store, keys):
    for key in keys:
        try:
            if key:
                token = store.read(key)
            else:
                token = store.other()
        except KeyError:
            continue
        finally:
            store.close()
        print(token)


def guarded_by_the_name_set_with_it(value):
    try:
        name, secret = value.split(":")
    except ValueError:
        name = None
    if name is not None:
        return secret
    return None


def guarded_by_truthiness_of_the_partner(value):
    try:
        name, secret = value.split(":")
    except ValueError:
        name = None
    if name and len(name) > 1:
        return secret
    return None


def guarded_with_a_handler_that_leaves(value):
    try:
        name, secret = value.split(":")
    except ValueError:
        name = None
    except OSError:
        return None
    if name is not None:
        print(secret)
    return name


def handler_resets_before_a_finally(store, log):
    try:
        host = store.read()
    except ValueError:
        host = None
    finally:
        log.close()
    return host


def nested_try_before_a_finally(store, log):
    try:
        try:
            host = store.read()
        except KeyError:
            host = ""
    except ValueError:
        host = None
    finally:
        log.close()
    return host


def match_with_a_catch_all_before_a_finally(store, log):
    try:
        match store:
            case 1:
                host = 1
            case _:
                host = 2
    except ValueError:
        host = None
    finally:
        log.close()
    return host


def conditional_value_under_the_same_flag(audio, probe):
    if audio:
        info = probe(audio)
    return info.get("rate") if audio else []


def none_before_the_try(x):
    res = None
    try:
        res = x.open()
    finally:
        if res:
            res.close()


def parameter_before_the_try(res):
    try:
        res = res.open()
    finally:
        res.close()


HANDLE = None


def outer_binding(x):
    global HANDLE
    try:
        HANDLE = x.open()
    finally:
        HANDLE.close()


def binding_cannot_raise(x):
    try:
        res = x
    finally:
        res.close()


def guarded_read(x, opened):
    try:
        res = x.open()
    finally:
        if opened:
            res.close()


def guarded_by_locals(x):
    try:
        res = x.open()
    finally:
        if "res" in locals():
            res.close()


def guarded_in_a_try(x):
    try:
        res = x.open()
    finally:
        try:
            res.close()
        except NameError:
            pass


def read_after_the_try(x):
    try:
        res = x.open()
    finally:
        x.done()
    return res


import contextlib


def after_nested_try(x, log):
    try:
        try:
            res = x.read()
        except KeyError:
            raise
    except ValueError:
        return None
    finally:
        log.close()
    return res


def after_for_range(x, log):
    try:
        for item in range(3):
            res = x.read(item)
    except ValueError:
        return None
    finally:
        log.close()
    return res


def after_for_else(x, log):
    try:
        for item in x.items():
            res = item
            break
        else:
            raise ValueError
    except ValueError:
        return None
    finally:
        log.close()
    return res


def after_while_true(x, log):
    try:
        while True:
            res = x.read()
            if res:
                break
    except ValueError:
        return None
    finally:
        log.close()
    return res


def finally_suppress(x):
    try:
        res = x.open()
    finally:
        with contextlib.suppress(NameError):
            res.close()


def finally_except_name_error(x):
    try:
        res = x.open()
    finally:
        try:
            res.close()
        except Exception:
            pass


def bare_except_in_finally(x):
    try:
        res = x.open()
    finally:
        try:
            res.close()
        except:
            pass


def rebound_in_finally(x):
    try:
        res = x.open()
    finally:
        for res in x.items():
            res.close()


def suppressed_but_cannot_raise(x):
    with contextlib.suppress(KeyError):
        res = x
    return res


def suppressed_and_bound_before(x):
    res = None
    with contextlib.suppress(KeyError):
        res = x.read()
    return res


def another_context_manager(x):
    with x.lock():
        res = x.read()
    return res


def own_suppress(x, suppress):
    with suppress(KeyError):
        res = x.read()
    return res


def nested_block_with_a_flag(x, opened):
    try:
        res = x.open()
    finally:
        for item in x.items():
            if opened:
                res.drop(item)
