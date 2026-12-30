from dataclasses import dataclass


@dataclass
class Settings:
    name: str = "x"
    created: float = make_stamp()


@dataclass(frozen=True)
class Frozen:
    created: float = make_stamp()


from dataclasses import dataclass
from typing import NewType

Hosts = NewType("Hosts", list)


@dataclass
class Cluster:
    hosts: Hosts = Hosts([])
