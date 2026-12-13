from typing import Union
import typing


def load(a: int | None) -> str | int:
    return a


text = "Union[int]"
# a: Union[int]
bare = Union


Alias = Union["Node", int]
Other = typing.Union[int, "Node", None]
Wide = Union[
    "Node",
    typing.Mapping[str, int],
    list[int],
]
Nested = Union[typing.Callable[["Node"], "Node"], "Leaf"]
