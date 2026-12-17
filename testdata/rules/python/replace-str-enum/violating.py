import enum
from enum import Enum


class Color(str, Enum):
    RED = "red"


class Level(str, enum.Enum):
    LOW = "low"
