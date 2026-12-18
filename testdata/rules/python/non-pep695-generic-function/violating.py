from typing import TypeVar

T = TypeVar("T")
K = TypeVar("K")
D = TypeVar("D", default=int)


def a(items: T) -> T:
    return items


def b(items: K) -> K:
    return items


def c(items: list[K]) -> int:
    return 1


def d(x: int) -> list[T]:
    return []


def e(x: int) -> T:
    return x
