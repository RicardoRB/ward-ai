class Box[_T]:
    pass


def first[_Item](items: list[_Item]) -> _Item:
    return items[0]


type Pair[_A, _B] = tuple[_A, _B]


class Private[_T2]:
    pass
