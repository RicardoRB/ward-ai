from typing import TypeAlias

_Number: TypeAlias = int | float
Public: TypeAlias = int


def double(value: _Number) -> _Number:
    return value * 2


# _Other: TypeAlias = int
TEXT = "_Other: TypeAlias = int"
