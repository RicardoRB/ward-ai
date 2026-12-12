from typing import Literal, Optional, TypeAlias, Union

Mode: TypeAlias = Literal["r", "w"]
Number: TypeAlias = Union[int, float]
other = make(Literal)
# Name = Optional[str]
text = "Name = Optional[str]"


def build():
    local = Optional[str]
    return local


class Holder:
    inner = Optional[int]
