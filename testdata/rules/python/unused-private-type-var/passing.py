from typing import TypeVar

_T = TypeVar("_T")
_Q = TypeVar("_Q")
T = TypeVar("T")


def first(items: list[_T]) -> _T:
    return items[0]


def second(items: "list[_Q]") -> "_Q":
    return items[0]


# _R = TypeVar("_R")
TEXT = "_R = TypeVar('_R')"
