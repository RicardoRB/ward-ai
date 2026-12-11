def test_without_a_test_framework_import(client):
    assert client is not None

    def check(value):
        assert value


class Suite:
    def test_method(self):
        assert self is not None


async def test_async_case(client):
    assert client


# assert in a comment
_quoted = 'assert x'
