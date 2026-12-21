class Box:
    items = []
    names: list[str] = []
    table = {}
    seen = set()


from dataclasses import dataclass


@dataclass
class Record:
    tags: list = []


class Wrapper(Base, metaclass=Meta):
    options = dict()
