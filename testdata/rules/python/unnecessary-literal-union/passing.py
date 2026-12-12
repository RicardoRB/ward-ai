from typing import Literal

first: Literal["a", "b"]
second: Literal["a"] | None
third: Literal["a"] | int
note = 'Literal["a"] | Literal["b"]'
# Literal["a"] | Literal["b"]
