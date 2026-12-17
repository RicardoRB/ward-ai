from typing import Generic, Protocol, TypeVar, override

T = TypeVar("T")


class Box(Generic[T]):
    def __init__(self, item: T) -> None:
        self.item = item


class Reader(Protocol[T]):
    def read(self) -> T: ...


class Named(dict, Generic[T]):
    @override
    def get(self, key, default=None):
        return super().get(key, default)
