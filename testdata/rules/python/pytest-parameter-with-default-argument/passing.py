import pytest


def test_total(items, factor):
    assert items * factor


def helper(items, factor=2):
    return items * factor


# def test_total(items, factor=2): inside a comment
TEXT = "def test_total(items, factor=2): pass"
