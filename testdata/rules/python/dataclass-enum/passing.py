import enum
from dataclasses import dataclass


@dataclass
class Point:
    x: int


@dataclass
class Named(Base):
    name: str


class Color(enum.Enum):
    RED = 1


@other
class Level(Enum):
    LOW = 1

# @dataclass
# class Mode(Enum):
_text = "@dataclass class Mode(Enum):"
