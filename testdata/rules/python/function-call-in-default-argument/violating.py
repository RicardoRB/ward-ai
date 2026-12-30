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


import time, uuid, random, os, secrets
from datetime import datetime
from collections.abc import Sequence, Mapping
from typing import Optional, NewType
from dataclasses import dataclass


def timed(at: float = time.time()):
    return at


def optional(at: Optional[float] = time.time()):
    return at


def named(key: str = str(uuid.uuid4())):
    return key


def rolled(value: int = random.randint(0, 9)):
    return value


def dated(at: str = datetime.now().isoformat()):
    return at


def rooted(at: str = os.getcwd(), key: str = secrets.token_hex()):
    return at, key


def listed(items: Sequence[str] = load()):
    return items


def mapped(items: Mapping[str, int] = load()):
    return items


def nested(items: tuple[list, ...] = load()):
    return items


def bare(items: tuple = load()):
    return items


@dataclass(frozen=True)
class Holder:
    items: list


def held(holder=Holder([])):
    return holder


def stamped(holder=Holder(time.time())):
    return holder


Moment = NewType("Moment", float)


def moment(at=Moment(time.time())):
    return at


def other(f):
    return f


def decorate(**options):
    return other


@decorate(frozen=True)
@dataclass
class Thawed:
    size: int


def thawed(value=Thawed(1)):
    return value


def shim():
    from pathlib import Path
    return Path


def located(where: Path = locate()):
    return where
