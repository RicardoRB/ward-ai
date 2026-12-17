from typing_extensions import Unpack, TypeVarTuple

Ts = TypeVarTuple("Ts")


def call(*args: Unpack[Ts]) -> None: ...
