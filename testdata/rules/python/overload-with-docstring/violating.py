from typing import overload


@overload
def parse(value: int) -> int:
    """Parse an int."""


@overload
def parse(value: str) -> str: ...


def parse(value):
    return value
