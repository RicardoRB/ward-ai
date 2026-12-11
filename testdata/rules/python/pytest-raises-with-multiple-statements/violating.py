import pytest


def test_a():
    with pytest.raises(ValueError):
        prepare()
        run()


def test_b():
    with pytest.raises(KeyError) as caught:
        key = 1
        lookup(key)
