if isinstance(x, int) or isinstance(y, str):
    pass


def check(value):
    if not isinstance(value, int) or isinstance(value, bool):
        raise TypeError("int expected")
    return value
