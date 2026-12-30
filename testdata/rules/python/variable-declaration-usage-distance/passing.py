def run():
    value = 1
    print(value)
    return value


def choose(kind):
    model = "base"
    if kind == 1:
        model = "one"
    elif kind == 2:
        model = "two"
    return model


from typing import Final


def far():
    limit: Final = 3
    a = 1
    b = 2
    c = 3
    d = 4
    return limit, a, b, c, d
