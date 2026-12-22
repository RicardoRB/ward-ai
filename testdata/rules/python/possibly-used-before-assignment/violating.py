def f(flag):
    if flag:
        result = 1
    return result


def local_abort(a):
    if a:
        z = 1
    else:
        abort(404)
    return z


def returns_none(msg) -> None:
    print(msg)


def uses_returning_function(kind):
    if kind == 1:
        value = 1
    else:
        returns_none("bad kind")
    return value


def uses_assert_condition(kind, other):
    if kind == 1:
        value = 1
    else:
        assert other
    return value


def uses_unknown_callee(kind):
    if kind == 1:
        value = 1
    else:
        unknown_fail("bad kind")
    return value


def capture_on_one_branch(value):
    match value:
        case [first]:
            pass
        case _:
            pass
    return first


import unittest
from helpers import maybe_fail


class NotATestCase:
    def check(self, kind):
        if kind == 1:
            value = 1
        else:
            self.fail("bad kind")
        return value


class UnknownBase(SomeUnknownBase):
    def check(self, kind):
        if kind == 1:
            value = 1
        else:
            self.fail("bad kind")
        return value


class FailsOnAnotherReceiver(unittest.TestCase):
    def check(self, kind, reporter):
        if kind == 1:
            value = 1
        else:
            reporter.fail("bad kind")
        return value

    def check_member(self, kind):
        if kind == 1:
            value = 1
        else:
            self.helper.fail("bad kind")
        return value


def fail_on_unknown_receiver(kind, tracker):
    if kind == 1:
        value = 1
    else:
        tracker.skip("bad kind")
    return value


def uses_imported_function_that_returns(kind):
    if kind == 1:
        value = 1
    else:
        maybe_fail("bad kind")
    return value


def not_the_pytest_module(kind, pytest):
    if kind == 1:
        value = 1
    else:
        pytest.fail("bad kind")
    return value


def not_seeded(model):
    previous = None
    while previous is not None:
        value = make()
        previous = model.get(value)
    return value


def other_test(ready, other, items):
    if ready:
        later = items[0]
    if other:
        return later
    return None


def nested_same_test(ready, items):
    if ready:
        if items:
            first = items[0]
        return first
    return None


def handler_falls_through(store, key):
    try:
        token = store.read(key)
    except KeyError:
        print("missing")
    return token


def handler_falls_through_with_cleanup(store, key):
    try:
        token = store.read(key)
    except KeyError:
        print("missing")
    finally:
        store.close()
    return token


def one_handler_falls_through(store, key):
    try:
        token = store.read(key)
    except KeyError:
        return None
    except OSError:
        print("io")
    finally:
        store.close()
    return token


def used_in_finally(store, key):
    try:
        token = store.read(key)
    except KeyError:
        return None
    finally:
        print(token)


def one_branch_binds_in_the_try(store, key, flag):
    try:
        if flag:
            token = store.read(key)
    except KeyError:
        return None
    finally:
        store.close()
    return token


def handler_resets_the_partner_to_a_value(value):
    try:
        name, secret = value.split(":")
    except ValueError:
        name = "x"
    if name is not None:
        return secret
    return None


def use_is_not_under_the_guard(value):
    try:
        name, secret = value.split(":")
    except ValueError:
        name = None
    print(secret)
    return name


def guard_is_a_different_name(value, other):
    try:
        name, secret = value.split(":")
    except ValueError:
        name = None
    if other is not None:
        return secret
    return name


def handler_falls_through_before_a_finally(store, log):
    try:
        host = store.read()
    except ValueError:
        log.warn()
    finally:
        log.close()
    return host


def nested_handler_falls_through(store, log):
    try:
        try:
            host = store.read()
        except KeyError:
            log.warn()
    finally:
        log.close()
    return host


def match_without_a_catch_all_before_a_finally(store, log):
    try:
        match store:
            case 1:
                host = 1
    finally:
        log.close()
    return host


def flag_changes_before_the_conditional_value(audio, probe):
    if audio:
        info = probe(audio)
    audio = probe(1)
    return info.get("rate") if audio else []


def only_a_finally(x):
    try:
        res = x.open()
    finally:
        res.close()


def only_a_finally_with_a_test(x):
    try:
        res = x.open()
    finally:
        if res:
            res.close()


import contextlib
from contextlib import suppress


def a_for_in_finally(x):
    try:
        res = x.open()
    finally:
        for _ in range(2):
            res.close()


def a_with_in_finally(x, lock):
    try:
        res = x.open()
    finally:
        with lock:
            res.close()


def a_try_in_finally(x):
    try:
        res = x.open()
    finally:
        try:
            res.close()
        except OSError:
            pass


def bound_by_with(x):
    try:
        with x.open() as res:
            res.read()
    finally:
        res.close()


def bound_in_with(x):
    try:
        with x.lock():
            res = x.open()
    finally:
        res.close()


def bound_in_for(x):
    try:
        for item in x.items():
            res = item
    finally:
        res.close()


def bound_in_while(x):
    try:
        while x.more():
            res = x.next()
    finally:
        res.close()


def bound_in_if(x, flag):
    try:
        if flag:
            res = x.open()
    finally:
        res.close()


def finally_if_else(x, flag):
    try:
        if flag:
            res = x.open()
        else:
            res = x.other()
    finally:
        res.close()


def finally_while_true(x):
    try:
        while True:
            res = x.open()
            break
    finally:
        res.close()


def finally_nested_finally(x):
    try:
        res = x.open()
    finally:
        try:
            x.done()
        finally:
            res.close()


def after_for(x, log):
    try:
        for item in x.items():
            res = item
    except ValueError:
        return None
    finally:
        log.close()
    return res


def after_match(x, log):
    try:
        match x:
            case 1:
                res = 1
    except ValueError:
        return None
    finally:
        log.close()
    return res


def after_suppress(x, log):
    try:
        with contextlib.suppress(KeyError):
            res = x.read()
    except ValueError:
        return None
    finally:
        log.close()
    return res


def after_suppress_no_finally(x):
    with contextlib.suppress(KeyError):
        res = x.read()
    return res


def after_suppress_no_handler(x, log):
    try:
        with contextlib.suppress(KeyError):
            res = x.read()
    finally:
        log.close()
    return res


def bound_in_for_range(x):
    try:
        for i in range(3):
            res = x.read(i)
    finally:
        res.close()


def break_before_the_binding(x, log):
    try:
        while True:
            if x.done():
                break
            res = x.read()
    except ValueError:
        return None
    finally:
        log.close()
    return res


def a_while_in_finally(x):
    try:
        res = x.open()
    finally:
        while x.busy():
            res.wait()


def a_try_that_misses_the_error(x):
    try:
        res = x.open()
    finally:
        try:
            res.close()
        finally:
            x.done()


def suppressed_under_a_guard(x, log, flag):
    try:
        with suppress(OSError):
            res = x.read()
    except ValueError:
        return None
    finally:
        log.close()
    return res
