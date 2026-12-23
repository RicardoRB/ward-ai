def f():
    print(value)
    value = 1



class C:
    value = value


def late(select):
    return 1 if value and (value := select) else 0


def local_doc():
    print(__doc__)
    __doc__ = "text"


def shadows_in_nested(listener):
    def cancel():
        print(listener)
        listener = None

    return cancel


class Ring:
    def turn(self):
        before, self._last = before, self._last
