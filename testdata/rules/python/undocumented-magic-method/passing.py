from typing import overload


class Box:
    """A box."""

    def __len__(self):
        """Count the items."""
        return 1

    def __init__(self):
        self.items = []

    def size(self):
        return len(self.items)


class _Hidden:
    def __len__(self):
        return 1


def helper():
    class Inner:
        def __len__(self):
            return 1

    return Inner


class Typed:
    """A typed box."""

    @overload
    def __getitem__(self, key: int) -> int: ...

    @overload
    def __getitem__(self, key: str) -> str: ...

    def __getitem__(self, key):
        """Return the item."""
        return key

NOTE = """this is a plain string, not a docstring."""
# """this one sits in a comment"""


def other():
    value = """this too is a plain string"""
    return value
