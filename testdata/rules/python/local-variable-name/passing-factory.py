import collections
import dataclasses

REGISTRY = None


def build():
    global REGISTRY
    REGISTRY = {}
    Point = collections.namedtuple("Point", ["x", "y"])
    Record = dataclasses.make_dataclass("Record", [("name", str)])
    Shape = type("Shape", (), {})
    return Point, Record, Shape
