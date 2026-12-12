from typing import TYPE_CHECKING, TypeAlias

if TYPE_CHECKING:
    from decimal import Decimal

Amount: TypeAlias = "Decimal"
Later: TypeAlias = "Widget"
Names: TypeAlias = list[str]


class Widget:
    pass
