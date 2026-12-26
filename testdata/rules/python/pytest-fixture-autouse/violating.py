import pytest
from pytest import fixture


@pytest.fixture(autouse=True)
def setup():
    return 1


@pytest.fixture(scope="session", autouse=True)
def database():
    return 2


@fixture(autouse=True)
def clock():
    return 3
