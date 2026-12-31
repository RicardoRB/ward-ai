def build(value=(1, 2)):
    return value


def reset(value=tuple()):
    return value
# def build(value=make()):
_quoted = 'def build(value=make()):'


from dataclasses import dataclass
from typing import NewType, Optional
from pathlib import Path

UserId = NewType("UserId", int)


@dataclass(frozen=True)
class Window:
    size: int


def keyed(user=UserId(1)):
    return user


def windowed(window=Window(3)):
    return window


def typed(names: frozenset[str] = load(), limit: Optional[int] = load(), pair: tuple[int, ...] | None = load()):
    return names, limit, pair


LIMIT = 3


@dataclass(slots=True, frozen=True)
class Stamp:
    at: int


def stamped(first=Stamp(LIMIT), second=Stamp(at=-1), third=Stamp((1, 2))):
    return first, second, third


def placed(where: Path = Path("x"), label: str = str(1)):
    return where, label


import datetime
import os
import time
import uuid
from datetime import timedelta
from os.path import join

HERE = Path(__file__).parent


def joined(a: str = os.path.join(HERE, "x"), b: str = join(HERE, "y"), c: str = os.path.dirname(__file__)):
    return a, b, c


def anchored(a: Path = Path(__file__).resolve(), b: Path = HERE.resolve(), c: Path = Path("/tmp")):
    return a, b, c


def measured(a: str = os.fspath(HERE), b: float = timedelta(days=1).total_seconds(), c: int = datetime.date(2020, 1, 1).year):
    return a, b, c


def fixed_ids(a: str = str(uuid.UUID("0" * 32)), b: str = str(uuid.uuid5(uuid.NAMESPACE_DNS, "x"))):
    return a, b


def formatted(a: str = time.ctime(0), b: str = time.strftime("%Y", time.gmtime(0))):
    return a, b


from os.path import abspath, dirname


def anchored_file(a: str = os.path.abspath(__file__), b: str = os.path.realpath(__file__), c: str = dirname(abspath(__file__))):
    return a, b, c


def project(a: str = Settings().stat(), b: bool = registry.exists("x"), c: str = loader.resolve()):
    return a, b, c


def next(value):
    return value


def declared(a: int = next(1), b: str = fetch()):
    return a, b
