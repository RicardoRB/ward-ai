class Sized:
    def __len__(self):
        return 0


class Named:
    def __str__(self) -> str:
        return "named"

    def __eq__(self, other) -> bool:
        return other is self


class Item:
    def __getitem__(self, key: int) -> str:
        return "x"

    def __eq__(self, other: "Item") -> bool:
        return other is self

    def __getattr__(self, name: str = "x"):
        return name

    def __get__(self, instance, owner=None):
        return self

    def __exit__(self, *exc):
        return None

    def __setitem__(self, key: dict[str, int], value: tuple[int, int]) -> None:
        return None

    def __len__(self, *, scale=1):
        return scale


def __getattr__(name):
    return name


def __dir__():
    return []


def __eq__(a, b, c):
    return a
