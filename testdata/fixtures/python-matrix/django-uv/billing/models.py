# Copyright 2026 Ward AI.
"""Fixture code for the Python matrix."""

from django.db import models


class Invoice(models.Model):
    """An invoice with a total."""

    total = models.IntegerField()

    def __str__(self) -> str:
        """Describe the invoice by its total."""
        return f"Invoice of {self.total}"
