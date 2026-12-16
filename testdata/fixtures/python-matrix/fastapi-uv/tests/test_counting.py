# Copyright 2026 Ward AI.
"""Fixture code for the Python matrix."""

from app.counting import order_count


def test_empty_list_has_no_orders() -> None:
    """An empty list has no orders."""
    assert order_count([]) == 0


def test_orders_are_counted() -> None:
    """Two orders are counted."""
    assert order_count([1, 2]) == 2
