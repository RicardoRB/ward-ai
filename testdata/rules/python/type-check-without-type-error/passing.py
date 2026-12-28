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

class _Missing:
    pass


class _Unset(object):
    """No value was given."""

    __slots__ = ()

    def __repr__(self):
        return "UNSET"


MISSING = _Missing()
UNSET = _Unset()


def required(value):
    if isinstance(value, _Missing):
        raise ValueError("value is required")


def given(value):
    if not isinstance(value, _Missing):
        raise RuntimeError("already given")


def either(value):
    if isinstance(value, (_Missing, _Unset)):
        raise ValueError("value is required")
