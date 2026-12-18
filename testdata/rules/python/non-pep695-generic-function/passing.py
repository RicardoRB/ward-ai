from typing import TypeVar

T = TypeVar("T")
D = TypeVar("D", default=int)


def first[U](items: list[U]) -> U:
    return items[0]


def plain(value: int) -> int:
    return value


def with_default(value: D) -> D:
    return value


class Box:
    def method(self, item: T) -> T:
        return item


def outer():
    def inner(item: T) -> T:
        return item

    return inner
