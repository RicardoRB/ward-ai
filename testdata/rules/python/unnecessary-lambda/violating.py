handler = lambda value: process(value)
method = lambda value: self.process(value)
pair = lambda left, right: combine(left, right)


def once(handlers):
    handler = handlers[0]
    return lambda value: handler(value)


def twice(first, second):
    handler = first
    handler = second
    return lambda value: handler(value)


def mapped(rows):
    return map(lambda row: later_helper(row), rows)


def later_helper(row):
    return row


others = [lambda value: convert(value) for item in items]
