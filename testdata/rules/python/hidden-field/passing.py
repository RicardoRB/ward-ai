name = 1


def run(value):
    return value


import pytest


@pytest.fixture
def client():
    return object()


def test_client(client):
    assert client


try:
    import fast
except ImportError as error:
    fast = None


def load():
    try:
        return fast
    except OSError as error:
        return error


try:
    import slow
except ImportError as err:
    slow = None
else:
    pass


def reload():
    try:
        return slow
    except (OSError, ValueError) as err:
        return err
