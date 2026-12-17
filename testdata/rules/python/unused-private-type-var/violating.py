from typing import TypeVar

_T = TypeVar("_T")
_U = TypeVar("_U")


def first(items: list[_U]) -> _U:
    return items[0]
