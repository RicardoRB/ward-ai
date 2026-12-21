def excludes_bool_first(timeout):
    if isinstance(timeout, bool) or not isinstance(timeout, (int, float)):
        raise ValueError("timeout")
    return timeout


def excludes_bool_in_the_condition(count):
    if not isinstance(count, int) or isinstance(count, bool):
        raise TypeError("count")
    return count


def not_bool_and_int(count):
    if isinstance(count, bool) or not isinstance(count, int):
        raise TypeError("count")


def separate_guard_first(count):
    if isinstance(count, bool):
        raise TypeError("count")
    if not isinstance(count, int):
        raise TypeError("count")
    return count


def separate_guard_after(count):
    if not isinstance(count, int):
        raise TypeError("count")
    if isinstance(count, bool):
        raise TypeError("count")
    return count


def exact_type(count):
    if type(count) is not int:
        raise TypeError("count")
    if type(count) in (int, float):
        return count


def exact_type_guard_elsewhere(count):
    if not isinstance(count, int):
        raise TypeError("count")
    return type(count) is int


def accepts_bool_on_purpose(flag):
    if not isinstance(flag, (int, bool)):
        raise TypeError("flag")


def other_types(value):
    if not isinstance(value, str):
        raise TypeError("value")
    if not isinstance(value, (int, str)):
        raise TypeError("value")
    if not isinstance(value, (list, dict)):
        raise TypeError("value")


def branch_does_not_leave(value):
    if not isinstance(value, int):
        value = int(value)
    if not isinstance(value, (int, float)):
        print("not a number")
    return value


def not_negated(value):
    if isinstance(value, (int, float)):
        raise ValueError("no numbers here")
    if isinstance(value, int):
        return False
    return value


def returns_not_implemented(self, other):
    if not isinstance(other, (int, float)):
        return NotImplemented
    return self.value + other


def returns_after_a_bool_guard(value):
    if isinstance(value, bool):
        return None
    if not isinstance(value, int):
        return None
    return value


def not_a_plain_name(items):
    if not isinstance(items[0], int):
        raise TypeError("first")
    if not isinstance(len(items), int):
        raise TypeError("len")


def a_string_and_a_comment():
    # if not isinstance(x, int): raise
    return "if not isinstance(x, int): raise ValueError"


def shadowed_builtins(value, int):
    return isinstance(value, int)


def isinstance(value, kind):
    return True


def local_isinstance(value):
    if not isinstance(value, int):
        raise ValueError("value")
