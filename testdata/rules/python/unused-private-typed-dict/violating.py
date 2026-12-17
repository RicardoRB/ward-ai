from typing import TypedDict


class _Options(TypedDict):
    name: str


class _Result(TypedDict):
    value: int


def run(options: _Result) -> None:
    return None
