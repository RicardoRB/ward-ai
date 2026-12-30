def build(value=make()):
    return value


from dataclasses import dataclass
from typing import NewType

Bag = NewType("Bag", list)


@dataclass
class Box:
    size: int


def bagged(bag=Bag([])):
    return bag


def boxed(box=Box(3)):
    return box


def listed(names: list[str] = load()):
    return names
