from typing import TypedDict


class Movie(TypedDict):
    name: str
    year: int


Other = TypedDict("Other")


# Movie = TypedDict("Movie", {"name": str})
TEXT = 'Movie = TypedDict("Movie", {"name": str})'
