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


import time
from dataclasses import dataclass
from typing import NewType

Moment = NewType("Moment", float)


@dataclass
class Event:
    at: float = Moment(time.time())
