import pytest


@pytest.fixture
def first():
    return 1


@pytest.fixture()
def second():
    return 2


@pytest.fixture(scope="module", autouse=True)
def third():
    return 3

# @pytest.fixture(1)
text = "@pytest.fixture(1)"
