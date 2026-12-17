import pytest


@pytest.fixture
@pytest.mark.asyncio
async def client():
    return object()
