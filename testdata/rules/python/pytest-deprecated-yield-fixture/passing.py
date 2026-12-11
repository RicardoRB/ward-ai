import pytest
import other


@pytest.fixture
def first():
    yield 1


@pytest.fixture(scope="module")
def second():
    yield 2


@other.yield_fixture
def third():
    yield 3

# @pytest.yield_fixture
text = "@pytest.yield_fixture"
