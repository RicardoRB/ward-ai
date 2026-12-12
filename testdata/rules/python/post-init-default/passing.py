from dataclasses import InitVar, dataclass


@dataclass
class Point:
    x: int
    scale: InitVar[int] = 2

    def __post_init__(self, scale):
        self.x *= scale


class Plain:
    def __post_init__(self, scale=2):
        self.scale = scale


note = "def __post_init__(self, scale=2)"
