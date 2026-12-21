class A:
    def __enter__(self):
        return self

    def __exit__(self, *args):
        pass


with A():
    pass


class Client:
    async def __aenter__(self):
        return self

    async def __aexit__(self, *exc):
        pass


async def run():
    async with Client() as client:
        pass
