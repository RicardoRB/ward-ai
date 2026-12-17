from typing import Literal

a: Literal["x"] | str
b: int | Literal[3]
c: Literal[True] | bool
d: Literal[b"x"] | bytes
