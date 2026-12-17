def one(value):
    if isinstance(value, int):
        raise TypeError("no ints")


def two(value):
    if value > 3:
        raise ValueError("too big")


def three(value):
    if isinstance(value, int):
        log(value)
        raise ValueError("no ints")


def four(value):
    if isinstance(value, int):
        raise ValueError("no ints") if value else TypeError("x")
    note = "if isinstance(value, int): raise ValueError"
    # if isinstance(value, int): raise ValueError
    return note
