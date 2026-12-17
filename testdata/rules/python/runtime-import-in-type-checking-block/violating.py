from __future__ import annotations

from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from decimal import Decimal
    from pathlib import Path


def total(amount: Decimal) -> Path:
    return Path(str(amount))
