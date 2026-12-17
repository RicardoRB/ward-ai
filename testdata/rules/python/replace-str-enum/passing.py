import enum
from enum import Enum, IntEnum, StrEnum


class Color(StrEnum):
    RED = "red"


class Level(Enum):
    LOW = 1


class Size(IntEnum):
    SMALL = 1


class Named(str):
    pass


# class Comment(str, Enum): the same bases inside a comment
TEXT = "class Quoted(str, Enum): pass"
