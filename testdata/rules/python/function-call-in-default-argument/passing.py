def build(value=(1, 2)):
    return value


def reset(value=tuple()):
    return value
# def build(value=make()):
_quoted = 'def build(value=make()):'


from dataclasses import dataclass
from typing import NewType, Optional
from collections.abc import Sequence

UserId = NewType("UserId", int)


@dataclass(frozen=True)
class Window:
    size: int


def keyed(user=UserId(1)):
    return user


def windowed(window=Window(3)):
    return window


def typed(names: frozenset[str] = load(), limit: Optional[int] = load(), items: Sequence[str] | None = load()):
    return names, limit, items
