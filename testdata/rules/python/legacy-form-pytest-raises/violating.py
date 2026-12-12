import pytest


def test_raises():
    pytest.raises(ValueError, int, "x")
    pytest.warns(UserWarning, warn_user, 1)
    pytest.raises(ValueError, lambda: int("x"))
