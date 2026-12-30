handler = process
other = lambda value: process(value, 1)
swapped = lambda left, right: combine(right, left)
self_call = lambda value: value.process(value)
default = lambda value=1: process(value)
empty = lambda: process()
# handler = lambda value: process(value)
_text = "lambda value: process(value)"


def late(handlers, first):
    handler = first
    callback = lambda value: handler(value)
    handler = handlers[0]
    return callback


def dropped(first):
    handler = first
    callback = lambda value: handler(value)
    del handler
    return callback


def looped(handlers):
    found = []
    for handler in handlers:
        found.append(lambda value: handler(value))
    return found


def defined(other):
    def handler(value):
        return value

    callback = lambda value: handler(value)
    handler = other
    return callback


current = handlers[0]
reader = lambda value: current(value)
current = handlers[1]

stale = handlers[0]
dropper = lambda value: stale(value)
del stale


def itself(first):
    handler = first
    handler = lambda value: handler(value)
    return handler


handlers = [lambda value: handler(value) for handler in registry]
named = {name: lambda value: convert(value) for name, convert in table}
