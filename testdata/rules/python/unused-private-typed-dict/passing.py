from typing import TypedDict


class _Result(TypedDict):
    value: int


class Options(TypedDict):
    name: str


class _Plain:
    pass


def run(options: _Result) -> None:
    return None


# class _Other(TypedDict): ...
TEXT = "class _Other(TypedDict): ..."
