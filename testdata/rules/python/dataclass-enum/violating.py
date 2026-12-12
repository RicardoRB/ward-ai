import enum
from dataclasses import dataclass
import dataclasses


@dataclass
class Color(enum.Enum):
    RED = 1


@dataclass(frozen=True)
class Level(Enum):
    LOW = 1


@dataclasses.dataclass
class Mode(Flag):
    A = 1
