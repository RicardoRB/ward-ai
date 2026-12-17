# Copyright 2026 Ward AI.
"""Pricing for the Python matrix."""


def price(qty: int) -> int:
    """Double the quantity; a negative quantity costs nothing."""
    if qty < 0:
        return 0
    return qty * 2
