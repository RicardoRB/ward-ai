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

from mylib import MISSING_TYPE


class _Marker(int):
    pass


class _Unused:
    pass


class _Holder:
    value = 1


class _Empty:
    pass


_ONE = _Marker()
_TWO = _Holder()
_THREE = _Empty()


def imported(value):
    if isinstance(value, MISSING_TYPE):
        raise ValueError("missing")


def subclass(value):
    if isinstance(value, _Marker):
        raise ValueError("missing")


def never_built(value):
    if isinstance(value, _Unused):
        raise ValueError("missing")


def with_data(value):
    if isinstance(value, _Holder):
        raise ValueError("missing")


def mixed(value):
    if isinstance(value, (_Empty, int)):
        raise ValueError("missing")
