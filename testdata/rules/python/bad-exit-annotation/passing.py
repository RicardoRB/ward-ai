from types import TracebackType


class Guard:
    def __exit__(
        self,
        exc_type: type[BaseException] | None,
        exc: BaseException | None,
        tb: TracebackType | None,
    ) -> None:
        pass

    async def __aexit__(self, exc_type, exc, tb) -> None:
        pass

    def __enter__(self, first: int, second: int, third: int, fourth: int) -> None:
        pass

    def other(self, a: int, b: int, c: int) -> None:
        pass


# def __exit__(self, a: int, b: int, c: int)
text = "def __exit__(self, a: int, b: int, c: int)"
