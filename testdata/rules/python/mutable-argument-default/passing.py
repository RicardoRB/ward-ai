def collect(items=None):
    return items or []
# def collect(items=[]):
_quoted = 'def collect(items=[]):'

noop = lambda items=[]: items


def build(name, modes: list[str] = None, *, extra=(), flag: bool = False):
    return name, modes, extra, flag


def annotated(items: list[int], other: dict[str, int]):
    return items, other


def call_default(a=list(), b=dict()):
    return a, b
