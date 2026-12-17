import pytest


@pytest.mark.parametrize(("left", "right"), [(1, 2)])
def test_one(left, right):
    pass


@pytest.mark.parametrize("value", [1, 2])
def test_two(value):
    pass


# @pytest.mark.parametrize("left, right", [(1, 2)]) inside a comment
TEXT = '@pytest.mark.parametrize("left, right", [(1, 2)])'
