from typing import Self, TypeVar

_S = TypeVar("_S", bound="Foo")
_T = TypeVar("_T")


class Foo:
    def __new__(cls, *args: str) -> Self: ...

    def copy(self, arg: bytes) -> Self: ...

    def pair(self: _S, other: _S) -> _S: ...

    def first(self, items: list[_T]) -> _T: ...


def convert(self: Foo) -> Foo: ...


class Bar:
    def make(self: Other) -> Other: ...
