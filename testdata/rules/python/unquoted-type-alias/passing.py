from typing import TYPE_CHECKING, TypeAlias

if TYPE_CHECKING:
    from decimal import Decimal

Amount: TypeAlias = "Decimal | None"
Count: TypeAlias = int
type Money = Decimal
