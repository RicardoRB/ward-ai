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
