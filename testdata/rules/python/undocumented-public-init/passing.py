class Box:
    """A box."""

    def __init__(self):
        """Create an empty box."""
        self.items = []


class _Hidden:
    def __init__(self):
        self.items = []


def helper() -> type:
    class Inner:
        def __init__(self):
            self.items = []

    return Inner


NOTE = """this is a plain string, not a docstring."""
# """this one sits in a comment"""


def other() -> str:
    value = """this too is a plain string"""
    return value
