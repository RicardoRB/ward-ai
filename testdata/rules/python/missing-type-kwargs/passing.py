def compute(first: int, **kwargs: int) -> int:
    return first


def positional(*args: int) -> None:
    ...


note = "def compute(**kwargs): ..."
# def compute(**kwargs): ...
