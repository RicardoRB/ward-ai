import pytest


@pytest.fixture("module")
def first():
    return 1


@pytest.fixture(None, "module")
def second():
    return 2
