import pytest


@pytest.fixture
def plain():
    return 1


@pytest.fixture()
def called():
    return 2


@pytest.fixture(scope="module", autouse=False)
def explicit():
    return 3


@other.fixture(autouse=True)
def elsewhere():
    return 4


def test_it(plain, called):
    assert plain
