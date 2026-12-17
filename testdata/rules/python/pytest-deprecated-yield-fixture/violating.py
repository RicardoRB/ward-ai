import pytest
from pytest import yield_fixture


@pytest.yield_fixture
def first():
    yield 1


@pytest.yield_fixture(scope="module")
def second():
    yield 2


@yield_fixture
def third():
    yield 3
