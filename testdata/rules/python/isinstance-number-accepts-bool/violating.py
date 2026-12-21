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
