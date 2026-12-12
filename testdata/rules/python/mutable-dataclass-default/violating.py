from dataclasses import dataclass
import dataclasses


@dataclass
class A:
    items: list = []
    table: dict = {}
    seen: set = {1, 2}


@dataclasses.dataclass(frozen=True)
class B:
    names: list = ["a"]
