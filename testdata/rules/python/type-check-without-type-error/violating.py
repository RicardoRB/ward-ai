def one(value):
    if isinstance(value, int):
        raise ValueError("no ints")


def two(value):
    if not isinstance(value, str):
        raise RuntimeError


def three(value):
    if callable(value):
        raise Exception("no callables")
    elif issubclass(value, int):
        raise TypeError("fine here")
