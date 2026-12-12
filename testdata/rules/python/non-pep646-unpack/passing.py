from typing import TypedDict, Unpack, TypeVarTuple

Ts = TypeVarTuple("Ts")


class Options(TypedDict):
    size: int


def call(*args: *Ts) -> None: ...


def other(**kwargs: Unpack[Options]) -> None:
    return None

# call(*args: Unpack[Ts])
TEXT = "call(*args: Unpack[Ts])"
