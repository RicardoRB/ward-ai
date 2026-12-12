import pytest


def test_a():
    pytest.fail()


def test_b():
    pytest.fail(pytrace=False)
