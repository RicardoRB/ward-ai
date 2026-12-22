def set_timeout(timeout):
    if not isinstance(timeout, (int, float)):
        raise ValueError("timeout")
    return timeout


def set_count(count):
    if not isinstance(count, int):
        raise TypeError("count must be an integer")
    return count


def is_number(value):
    if not isinstance(value, (int, float, complex)):
        return False
    return True


def with_other_check(limit):
    if not isinstance(limit, (int, float)) or limit < 0:
        raise ValueError("limit")
    return limit


class Options:
    def configure(self, retries):
        if not isinstance(self.retries, int):
            raise TypeError("retries")
        if not isinstance(retries, int):
            raise TypeError("retries")


def returns_none(value):
    if not isinstance(value, int):
        return None
    return value


def returns_a_value(value):
    if not isinstance(value, (int, float)):
        return -1
    return value


def returns_nothing(value):
    if not isinstance(value, int):
        return
    print(value)


def positive_guard_before_a_raise(v):
    if isinstance(v, int):
        return v * 2
    raise TypeError("v")


def asserted(v):
    assert isinstance(v, int)
    return v


def positive_guard_with_a_raising_else(v, use):
    if isinstance(v, (int, float)):
        use(v)
    else:
        raise TypeError("v")


def one_of_two_types(v, use):
    if isinstance(v, str) or isinstance(v, int):
        use(v)
    else:
        raise TypeError("v")


def positive_guard_before_return_none(v):
    if isinstance(v, int):
        return v * 2
    return None


def positive_guard_before_a_bare_return(v, use):
    if isinstance(v, int):
        use(v)
        return
    return


def positive_guard_with_an_else_that_returns_none(v, use):
    if isinstance(v, int):
        use(v)
    else:
        return None


def asks_until_a_number(value, ask):
    while not isinstance(value, int):
        value = ask()
    return value


def loops_over_numbers(node):
    while node is not None and isinstance(node.value, int):
        node = node.next


def keeps_numbers(values):
    return [v for v in values if isinstance(v, int)]


def keeps_others(values):
    return {v for v in values if not isinstance(v, (int, float))}


def every_one(values):
    if not all(isinstance(v, int) for v in values):
        raise TypeError("values")


def any_of_a_list(values):
    return any([isinstance(v, int) for v in values])
