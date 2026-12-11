from dataclasses import dataclass, field
from typing import ClassVar


@dataclass
class A:
    items: list = field(default_factory=list)
    shared: ClassVar[list] = []
    count: int = 0
    pair: tuple = ()


class B:
    items: list = []

# items: list = []
text = "items: list = []"
