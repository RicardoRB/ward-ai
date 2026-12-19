def compute(value: int) -> int:
    return value


def _private(value) -> int:
    return value


class Shape:
    def __init__(self):
        """Create."""
        self.size = 1

    @staticmethod
    def make():
        return 1

    @classmethod
    def build(cls) -> "Shape":
        """Build."""
        return cls()


NOTE = "def compute(value): ..."
# def compute(value): ...


def outer() -> None:
    def check(value):
        return value
