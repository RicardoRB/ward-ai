from dataclasses import InitVar, dataclass


@dataclass
class Point:
    x: int
    scale: InitVar[int]

    def __post_init__(self, scale=2):
        self.x *= scale
