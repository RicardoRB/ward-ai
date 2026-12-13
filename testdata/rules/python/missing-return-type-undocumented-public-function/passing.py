def compute(value: int) -> int:
    return value


def _private(value):
    return value


class Shape:
    def __init__(self):
        self.size = 1

    @staticmethod
    def make():
        return 1

    @classmethod
    def build(cls):
        return cls()


note = "def compute(value): ..."
# def compute(value): ...


def outer() -> None:
    def check(value):
        return value
