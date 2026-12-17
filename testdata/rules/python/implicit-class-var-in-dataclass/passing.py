from dataclasses import dataclass


@dataclass
class Point:
    x: int
    unit: str = "cm"
    __slots__ = ()


class Plain:
    unit = "cm"


# unit = "cm"
TEXT = "unit = 'cm'"
