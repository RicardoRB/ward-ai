from typing import Literal

a: Literal["x"] | int
b: Literal[3] | str
c: Literal["x", "y"]
d: Literal[b"x"] | str
e: Literal[True] | int
note = 'Literal["x"] | str'
# Literal["x"] | str
