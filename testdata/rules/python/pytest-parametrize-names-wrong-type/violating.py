import pytest


@pytest.mark.parametrize("left, right", [(1, 2)])
def test_one(left, right):
    pass


@pytest.mark.parametrize(["left", "right"], [(1, 2)])
def test_two(left, right):
    pass
