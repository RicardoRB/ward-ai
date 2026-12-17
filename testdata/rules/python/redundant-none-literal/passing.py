from typing import Literal, Optional

a: None
b: Optional[Literal["x"]]
c: Literal["x", "y"]
d: Literal[1]
# a: Literal[None]
_text = "Literal[None]"
