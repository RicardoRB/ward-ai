from typing import Unpack, TypeVarTuple

Ts = TypeVarTuple("Ts")


def call(*args: Unpack[Ts]) -> None: ...


class Row(tuple[Unpack[Ts]]): ...
