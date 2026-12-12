import pytest


@pytest.mark.parametrize("value", [1, 2])
def test_one(value):
    pass


@pytest.mark.parametrize("value", cases)
def test_two(value):
    pass


# @pytest.mark.parametrize("value", (1, 2)) inside a comment
TEXT = '@pytest.mark.parametrize("value", (1, 2))'
