# Copyright 2026 Ward AI.
"""Fixture code for the Python matrix."""

from django.db import models


class Order(models.Model):
    """An order with a quantity."""

    quantity = models.IntegerField()

    def __str__(self) -> str:
        """Describe the order by its quantity."""
        return f"Order of {self.quantity}"
