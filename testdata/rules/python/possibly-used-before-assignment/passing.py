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


import asyncio
import os
import sys
from sys import exit as leave_program
from typing import Never, NoReturn


def stop_with_message(text):
    print(text, file=sys.stderr)
    sys.exit(1)


def read_or_stop(raw):
    try:
        text = raw.decode("utf-8")
    except UnicodeDecodeError:
        stop_with_message("bad")
    return text


def stop_annotated_none(text: str) -> None:
    raise ValueError(text)


def stop_annotated_no_return() -> NoReturn:
    raise ValueError


def stop_annotated_never() -> Never:
    raise ValueError


def stop_by_alias():
    leave_program(2)


def stop_hard():
    os._exit(1)


def stop_by_assert():
    assert False, "unreachable"


def after_the_chain(flag):
    if flag:
        verdict = 1
    else:
        stop_through_another()
    return verdict


def stop_through_another():
    stop_last_link()


def stop_last_link():
    raise RuntimeError("done")


def stop_on_every_branch(code):
    if code > 1:
        raise ValueError(code)
    elif code:
        stop_hard()
    else:
        sys.exit(code)


def stop_on_every_case(code):
    match code:
        case 1:
            raise ValueError(code)
        case _:
            stop_by_alias()


def stop_after_writing(path):
    with open(path, "w") as log:
        log.write("bye")
        sys.exit(1)


def stop_in_every_handler():
    try:
        sys.exit(1)
    except SystemExit:
        raise RuntimeError("again")
    finally:
        print("bye")


def stop_in_finally():
    try:
        print("bye")
    finally:
        sys.exit(1)


def stop_in_else():
    try:
        print("bye")
    except ValueError:
        raise
    else:
        sys.exit(1)


def stop_after_serving(server):
    while True:
        server.handle()


def stop_after_the_items(items):
    for item in items:
        print(item)
    else:
        sys.exit(1)


async def stop_the_loop():
    await asyncio.sleep(1)
    raise RuntimeError("stopped")


def called_in_except(raw):
    try:
        verdict = int(raw)
    except ValueError:
        stop_annotated_none("bad")
    return verdict


def called_in_elif(code):
    if code > 1:
        verdict = 1
    elif code:
        stop_annotated_no_return()
    else:
        stop_annotated_never()
    return verdict


def called_in_a_case(code):
    match code:
        case 1:
            verdict = 1
        case 2:
            stop_on_every_branch(code)
        case _:
            stop_on_every_case(code)
    return verdict


def called_in_a_with(lock, flag):
    if flag:
        verdict = 1
    else:
        with lock:
            stop_after_writing("log")
    return verdict


def called_in_a_try_else(flag):
    try:
        print(flag)
    except ValueError:
        verdict = 1
    else:
        stop_in_every_handler()
    return verdict


def called_in_a_loop_else(items):
    for item in items:
        verdict = item
        break
    else:
        stop_in_finally()
    return verdict


def called_with_long_arguments(flag):
    if flag:
        verdict = 1
    else:
        stop_with_message(
            """two
lines""".format(flag, (flag)),
        )
    return verdict


def called_after_the_other_shapes(flag, server, items):
    if flag == 1:
        verdict = 1
    elif flag == 2:
        stop_in_else()
    elif flag == 3:
        stop_after_serving(server)
    elif flag == 4:
        stop_after_the_items(items)
    else:
        stop_by_assert()
    return verdict


async def awaited_in_a_branch(flag):
    if flag:
        verdict = 1
    else:
        await stop_the_loop()
    return verdict


def called_from_a_nested_function(flag):
    def inner():
        if flag:
            verdict = 1
        else:
            stop_hard()
        return verdict

    return inner


def stop_annotated_with_a_value(text: str) -> str:
    raise NotImplementedError(text)


def stop_by_returning_a_call(text):
    if text:
        return stop_with_message(text)
    raise ValueError(text)


def stop_before_a_return():
    sys.exit(1)
    return None


async def stop_by_returning_an_await():
    return await stop_the_loop()


async def called_after_the_forms_of_return(flag):
    if flag == 1:
        verdict = 1
    elif flag == 2:
        stop_annotated_with_a_value("x")
    elif flag == 3:
        stop_by_returning_a_call("x")
    elif flag == 4:
        stop_before_a_return()
    else:
        await stop_by_returning_an_await()
    return verdict


from typing_extensions import assert_never


def checked(suffix):
    if suffix == "d":
        value = 1
    elif suffix == "m":
        value = 2
    else:
        assert_never(suffix)
    return value


def narrowed(flag, other):
    if flag:
        value = 1
    if other and flag:
        return value
    return 0


def once(pending):
    if pending:
        value = 1
        pending = False
    if pending:
        return value
    return 0


def never_again(done):
    if not done:
        value = 1
        done = True
    if not done:
        return value
    return 0


def notes_taken(flag):
    notes = False
    if flag:
        value = 1
        notes = True
    if notes:
        return value
    return 0
