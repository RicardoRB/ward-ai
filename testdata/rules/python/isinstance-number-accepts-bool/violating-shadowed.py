def isinstance_of(value, kind):
    return type(value) is kind


def port(value):
    if not isinstance(value, int):
        raise TypeError("a port is a number")
    return value
