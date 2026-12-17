from typing import Protocol


class _Reader(Protocol):
    def read(self) -> str: ...


class _Writer(Protocol):
    def write(self, value: str) -> None: ...


def save(target: _Writer) -> None:
    target.write("x")
