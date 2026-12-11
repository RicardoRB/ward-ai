import collections
from typing import NamedTuple


class Point(NamedTuple):
    x: int
    y: int


counts = collections.Counter()
# collections.namedtuple("A", "b")
_text = 'collections.namedtuple("A", "b")'
