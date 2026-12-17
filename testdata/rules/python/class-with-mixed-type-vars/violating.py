from typing import Generic, Protocol, TypeVar

T = TypeVar("T")


class Box[T](Generic[T]):
    pass


class Source[T](Protocol[T]):
    pass


class Pair[K, V](typing.Generic[K, V], dict):
    pass
