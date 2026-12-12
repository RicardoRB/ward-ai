from typing import Generic, Protocol, TypeVar

T = TypeVar("T")


class Box[T]:
    pass


class Source[T](Protocol):
    pass


class Old(Generic[T]):
    pass


class Pair[K, V](dict):
    pass
