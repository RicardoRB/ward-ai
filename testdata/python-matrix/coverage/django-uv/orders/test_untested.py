# Copyright 2026 Ward AI.
"""Loads the module without calling it."""

from orders import untested


def test_module_is_loaded() -> None:
    """The module exists, and its function stays uncalled."""
    assert callable(untested.total)
