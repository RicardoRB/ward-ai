import pytest


@pytest.mark.parametrize("value", [1, 2, 3])
def test_a(value):
    pass


@pytest.mark.parametrize(("a", "b"), [(1, 2), (2, 1)])
def test_b(a, b):
    pass


@pytest.mark.parametrize("value", values)
def test_c(value):
    pass

# parametrize(1, [1, 1])
text = "parametrize(1, [1, 1])"
