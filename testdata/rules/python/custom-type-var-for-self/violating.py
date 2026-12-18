from typing import TypeVar

_S = TypeVar("_S", bound="Foo")


class Foo:
    def __new__(cls: type[_S], *args: str) -> _S: ...

    def copy(self: _S, arg: bytes) -> _S: ...

    @classmethod
    def build(cls: type[_S], arg: int) -> _S: ...
