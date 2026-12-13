from typing import Literal

a: Literal["x", "y"]
b: Literal[1, "1"]
c: Literal["x"]
note = 'Literal["x", "x"]'
# Literal["x", "x"]
e: Literal["a", "b", "c", "d"]
f: list[Literal["name", "slug", "tags", "timeout"]]
g: Literal[1, 2, 3]
