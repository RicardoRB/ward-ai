from typing import NamedTuple


class Point(NamedTuple):
    x: int
    y: int

Dynamic = collections.namedtuple("Dynamic", fields)
# Point = collections.namedtuple("Point", ["x", "y"])
_quoted = 'Point = collections.namedtuple("Point", ["x", "y"])'
