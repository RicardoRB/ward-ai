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
