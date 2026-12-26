def compute(value: int, scale: int = 2) -> int:
    return value


class Shape:
    def area(self, width: int) -> int:
        return width

    @classmethod
    def build(cls, size: int) -> "Shape":
        return cls()


def variadic(*args: int, **kwargs: int) -> None:
    ...


note = "def compute(value): ..."
# def compute(value): ...


def bare_variadic(first: int, *args, **kwargs) -> None:
    ...


variadic(1)
bare_variadic(1)
