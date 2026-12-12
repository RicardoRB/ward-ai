import pytest


def test_raises():
    with pytest.raises(ValueError):
        int("x")
    with pytest.raises(ValueError, match="invalid"):
        int("x")
    with pytest.warns(UserWarning):
        warn_user()
    note = 'pytest.raises(ValueError, int, "x")'
    # pytest.raises(ValueError, int, "x")
