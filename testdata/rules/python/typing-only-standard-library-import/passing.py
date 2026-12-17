from __future__ import annotations

import os
from decimal import Decimal
from typing import Optional


def total(amount: Decimal, base: Optional[str]) -> Decimal:
    return amount + Decimal(os.getcwd())
