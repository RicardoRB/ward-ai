from typing import Protocol


class _Writer(Protocol):
    def write(self, value: str) -> None: ...


class Reader(Protocol):
    def read(self) -> str: ...


class _Helper:
    pass


def save(target: _Writer) -> None:
    target.write("x")


# class _Other(Protocol): ...
TEXT = "class _Other(Protocol): ..."
