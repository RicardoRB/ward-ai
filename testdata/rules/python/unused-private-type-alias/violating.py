from typing import TypeAlias

_Number: TypeAlias = int | float
_Name: TypeAlias = str


def show(name: _Name) -> str:
    return name
