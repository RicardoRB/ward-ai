import pytest


@pytest.fixture
def client():
    value = object()
    yield value
    value.close()


@pytest.fixture
def pair():
    yield 1
    yield 2


def plain():
    yield 1


# yield inside a comment
TEXT = "yield 1"
