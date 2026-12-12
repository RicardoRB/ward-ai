def load(a: float, b: complex) -> float:
    return a


def other(c: int | str | None, d: float | None):
    return c


def check(x):
    return isinstance(x, int | float)


flags = 1 | 2
text = "int | float"
# a: int | float
