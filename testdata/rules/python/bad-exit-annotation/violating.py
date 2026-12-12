class Guard:
    def __exit__(self, exc_type: type, exc: BaseException, tb: object) -> None:
        pass

    async def __aexit__(self, exc_type: type[BaseException], exc: Exception | None, tb: str) -> None:
        pass
