from typing import Generator


class Box:
    def __iter__(self) -> Generator[int]:
        return iter([])


class Plain:
    def __iter__(self) -> Generator:
        return iter([])


class Dotted:
    def __iter__(self) -> typing.Generator[int]:
        return iter([])
