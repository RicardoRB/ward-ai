import pytest


def test_a():
    with pytest.warns(UserWarning):
        prepare()
        run()
