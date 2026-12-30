from typing import TYPE_CHECKING, TypeAlias

if TYPE_CHECKING:
    from decimal import Decimal

Amount: TypeAlias = "Decimal"
Later: TypeAlias = "Widget"
Names: TypeAlias = list[str]


class Widget:
    pass


from typing import TypeAlias
from store import Query

Rows: TypeAlias = "Query[int]"
Model: TypeAlias = "store.Model"


from typing import TypeAlias
from store import Table


class Plain:
    pass


Grid: TypeAlias = "Table[int]"
Wrapped: TypeAlias = "Plain[int]"
