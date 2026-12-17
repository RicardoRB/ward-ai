import pytest


@pytest.fixture
def client():
    setup()
    yield object()
