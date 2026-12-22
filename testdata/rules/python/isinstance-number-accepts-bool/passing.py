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


def positive_guard_that_excludes_bool(v):
    if isinstance(v, int) and not isinstance(v, bool):
        return v * 2
    raise TypeError("v")


def asserted_without_bool(v):
    assert not isinstance(v, bool)
    assert isinstance(v, int)
    return v


def asserted_something_else(v):
    assert not isinstance(v, int)
    assert isinstance(v, str)


def picks_a_branch(v):
    if isinstance(v, int):
        return v * 2
    return v


def picks_a_branch_with_an_else(v, use):
    if isinstance(v, int):
        use(v)
    else:
        use(str(v))


def raises_inside_the_branch(v):
    if isinstance(v, int):
        raise ValueError("no numbers here")
    raise TypeError("v")


def falls_through_to_a_raise(v, log):
    if isinstance(v, int):
        log(v)
    raise TypeError("v")


def filters_without_bool(values):
    return [v for v in values if isinstance(v, int) and not isinstance(v, bool)]


def every_one_without_bool(values):
    return all(isinstance(n, int) and not isinstance(n, bool) for n in values)


def asks_until_an_exact_number(value, ask):
    while type(value) is not int:
        value = ask()


def picks_per_item(values):
    return [v * 2 if isinstance(v, int) else v for v in values]


def lists_the_answers(values):
    return [isinstance(x, int) for x in values]


def filters_strings(values):
    while isinstance(values, list):
        values = [w for w in values if isinstance(w, str)]


def returns_none_from_the_number_branch(v):
    if isinstance(v, int):
        return None
    return None


def returns_none_from_the_number_branch_only(v, use):
    if isinstance(v, int):
        return
    else:
        use(v)


def shadowed_all(values, all):
    return all(isinstance(z, int) for z in values)
