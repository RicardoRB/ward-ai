import pytest


def test_one(db, value, _extra=1):
    assert value


def test_two(_):
    assert 1


def helper(_db):
    return 1


# def test_one(_db): pass
TEXT = "def test_one(_db): pass"
