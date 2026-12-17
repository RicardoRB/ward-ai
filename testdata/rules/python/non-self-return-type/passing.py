from typing import Self


class Builder:
    def __enter__(self) -> Self:
        return self

    def __iadd__(self, other) -> Self:
        return self

    def __exit__(self, *args) -> None:
        return None

    def copy(self) -> "Builder":
        return self

    def __new__(cls) -> "Other":
        return cls


class Meta(type):
    def __new__(mcs, *args) -> "Meta":
        return super().__new__(mcs, *args)


def __enter__(self) -> "Builder":
    return self


# def __enter__(self) -> "Builder": inside a comment
TEXT = "def __enter__(self) -> 'Builder'"
