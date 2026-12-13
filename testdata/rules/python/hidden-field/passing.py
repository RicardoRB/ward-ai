name = 1


def run(value):
    return value


import pytest


@pytest.fixture
def client():
    return object()


def test_client(client):
    assert client
