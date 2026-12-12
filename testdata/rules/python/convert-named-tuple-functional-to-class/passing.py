from typing import NamedTuple


class Point(NamedTuple):
    x: int
    y: int


Other = NamedTuple("Other")


def build():
    return NamedTuple


# Point = NamedTuple("Point", [("x", int)])
TEXT = 'Point = NamedTuple("Point", [("x", int)])'
