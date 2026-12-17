from typing import Literal

a: Literal[1, 2]
b: Literal["x"]
c: list[Literal[1]]
# a: Literal[Literal[1]]
_text = "Literal[Literal[1]]"
