from typing import Iterable


class Box:
    def __iter__(self) -> Iterable[int]:
        return iter([])


class Plain:
    def __iter__(self) -> Iterable:
        return iter([])


class Dotted:
    def __iter__(self) -> typing.Iterable[int]:
        return iter([])
