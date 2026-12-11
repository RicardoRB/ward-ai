import pytest


def test_a():
    with pytest.raises(Exception):
        run()
    with pytest.raises(ValueError):
        run()
    with pytest.raises(OSError) as caught:
        run()
