def hello(request):
    return request


def test_nested():
    def hello():
        return 1

    return hello()


async def test_other(client):
    def hello() -> int:
        return 2

    return await client.post(content=hello())
