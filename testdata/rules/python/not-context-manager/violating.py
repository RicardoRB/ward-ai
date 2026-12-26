class A:
    pass


with A():
    pass


class OnlyAsync:
    async def __aenter__(self):
        return self

    async def __aexit__(self, *exc):
        pass


with OnlyAsync() as handle:
    pass
