import pytest


def test_messages():
    with pytest.raises(ValueError, match="bad value: 1.5"):
        raise ValueError("bad value: 1.5")
    with pytest.warns(UserWarning, match="call f(x)"):
        pass
