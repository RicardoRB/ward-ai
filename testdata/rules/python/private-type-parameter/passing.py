class Box[T]:
    pass


def first[Item, *Ts](items: list[Item]) -> Item:
    return items[0]


type Pair[A, B] = tuple[A, B]

# class Hidden[_T]: pass
TEXT = "class Hidden[_T]: pass"


class Sunder[_T_]:
    pass
