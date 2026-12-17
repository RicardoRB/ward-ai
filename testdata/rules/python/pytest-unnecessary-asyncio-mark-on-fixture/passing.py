import pytest


@pytest.fixture
async def client():
    return object()


@pytest.mark.asyncio
async def test_client():
    pass


# @pytest.mark.asyncio inside a comment
TEXT = "@pytest.mark.asyncio"
