import os


def g(x):
    return len(os.sep) + x
from enum import Enum


class Kind(Enum):
    PUBLIC = 1


type UserId = int


def scale[T: (int, float)](price: T, factor: T) -> T:
    return price * factor


def handle(kind, perms):
    match kind:
        case Kind.PUBLIC:
            return f"{', '.join([p for p in perms])}"
        case other:
            return other


class Box[T]:
    def get(self, item: T) -> T:
        self.last = item
        return item


def shape(point):
    match point:
        case [first, *rest] as whole:
            return first, rest, whole
        case {"k": Kind.PUBLIC, **extra}:
            return extra
        case Box(item=value):
            return value


def short(value, maxsize=10):
    return str(value)[:maxsize]


def show(value):
    return f"[{short(value, maxsize=42)}]"


class Mapping:
    def __init__(self, expected):
        self.expected = expected

    def __repr__(self):
        return f"approx({ ({k: str(v) for k, v in self.expected.items()})!r})"
