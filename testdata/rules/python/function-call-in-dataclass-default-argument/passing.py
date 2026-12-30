from dataclasses import dataclass, field


@dataclass
class Settings:
    name: str = "x"
    tags: list = field(default_factory=list)
    limit: int = int("3")
    items: tuple = tuple()


class Plain:
    created: float = make_stamp()


text = "created: float = make_stamp()"
# created: float = make_stamp()


from dataclasses import dataclass
from typing import NewType

Port = NewType("Port", int)


@dataclass
class Server:
    port: Port = Port(80)
