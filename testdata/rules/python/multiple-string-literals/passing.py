def route(kind):
    """Pick the "alpha-name" route."""
    if kind == "ab":
        return "ab"
    if kind == "ab":
        return "ab"
    if kind == "ab":
        return "ab"
    return f"{kind}-x"


# "alpha-name" "alpha-name" "alpha-name" "alpha-name"
TEXT = ("beta" "gamma-x", "gamma-x")


import typing
import typing as t
import typing_extensions
from typing import Literal, Optional
from typing import Literal as L

Mode = Literal["read-mode", "write-mode"]
Other = typing.Literal["read-mode", "write-mode"]
Third = t.Literal["read-mode", "write-mode"]
Fourth = L["read-mode", "write-mode"]
Fifth = typing_extensions.Literal["read-mode", "write-mode"]
Nested = Optional[Literal["read-mode", "write-mode"]]
type Modern = Literal["read-mode", "write-mode"]
Union = list[Literal["read-mode"]] | dict[str, L["write-mode"]]


def parameters(mode: Literal["read-mode", "write-mode"], other: t.Literal["read-mode"] = "read-mode") -> Literal["write-mode"]:
    return "write-mode"


def returns(flag: bool) -> Optional[typing.Literal["read-mode", "write-mode"]]:
    value: Literal["read-mode"] = "read-mode"
    return None if flag else value
