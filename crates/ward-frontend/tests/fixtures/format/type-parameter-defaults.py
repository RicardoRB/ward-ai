class Flow[T: int = int]:
    """A flow."""


class Button[**P = []]:
    """A button."""


class Row[T: (int, str) = str, *Ts = *tuple[int, str], **P = [int, str]]:
    """A row."""


def listen[T = dict[str, int]](value: T) -> T:
    return value


async def wait[K, V: list[int] | None = None](key: K) -> V: ...


type Pair[*Ts = *tuple[int, str]] = tuple[*Ts]
type Either[A=int|str,B="B"] = A | B
