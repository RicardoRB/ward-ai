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


@pytest.fixture
def opened(app):
    with app.context() as ctx:
        yield ctx


@pytest.fixture
def guarded(app):
    try:
        yield app
    finally:
        app.close()


@pytest.fixture
def delegated(server):
    yield from serve(server)
