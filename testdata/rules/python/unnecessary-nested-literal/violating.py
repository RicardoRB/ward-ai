from typing import Literal
import typing

a: Literal[Literal[1], 2]
b: Literal[Literal["x"]]
c: typing.Literal[1, typing.Literal[2]]
