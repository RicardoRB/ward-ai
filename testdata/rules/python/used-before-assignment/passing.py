def f():
    value = 1
    print(value)
try:
    import json
except ImportError:
    json = None
print(json)


def keyed(rows):
    pairs = {email.name: email for email in rows}
    email = "last"
    return pairs, email


class Interrupted(Exception):
    pass


class Session:
    Interrupted = Interrupted


def first(select):
    return (
        select_expr
        if isinstance((select_expr := select[0]), tuple)
        else [select_expr]
    )


__doc__ = expand(__doc__)
__all__ = [__name__, __file__]
__file__ = str(__file__)


def subscribe(listener, registry):
    registry.items.append(listener)

    def cancel():
        if listener in registry.items:
            registry.items.remove(listener)

    return cancel


def pick(mode):
    def run():
        if mode == "x":
            return 1
        return 2

    return run


class Panel:
    def place(self, kind):
        before, self._last = self._last, kind
        if before not in ("a", "b"):
            return None
        return before

    def rotate(self, items):
        [first, *self.rest] = items
        (head, items[0]) = first, head_of(first)
        return first, head

    def walk(self, pairs):
        for name, self.current in pairs:
            print(name)


def unsubscribe(listener, registry):
    def cancel():
        if listener not in registry.items:
            return
        registry.items.remove(listener)

    return cancel


def chooser(mode):
    def run():
        if mode in ("a", "b"):
            return mode
        return None

    return run
