from typing import Union


def load(a: int | None) -> str | int:
    return a


text = "Union[int]"
# a: Union[int]
bare = Union
