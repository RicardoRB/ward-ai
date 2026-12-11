import pytest


@pytest.mark.parametrize("value", [1, 2, 1])
def test_a(value):
    pass


@pytest.mark.parametrize(("a", "b"), [(1, 2), (3, 4), (1, 2)])
def test_b(a, b):
    pass
