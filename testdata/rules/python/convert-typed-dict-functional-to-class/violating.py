import typing
from typing import TypedDict

Movie = TypedDict("Movie", {"name": str, "year": int})
Show = typing.TypedDict("Show", {"name": str})
