from typing import TypeAlias

Names: TypeAlias = "list[str]"


from typing import TypeAlias

Key: TypeAlias = "int | str"


import decimal
from typing import Dict, Generic, List, Optional, TypeAlias, TypeVar

T = TypeVar("T")


class Item:
    pass


class Box(Generic[T]):
    pass


Ages: TypeAlias = "Dict[str, int]"
Size: TypeAlias = "Optional[int]"
Items: TypeAlias = "List[Item]"
Boxed: TypeAlias = "Box[int]"
Money: TypeAlias = "decimal.Decimal"
