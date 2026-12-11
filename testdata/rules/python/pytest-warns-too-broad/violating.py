import pytest


def test_a():
    with pytest.warns(Warning):
        run()
    with pytest.warns(UserWarning):
        run()
    with pytest.warns(DeprecationWarning) as caught:
        run()
