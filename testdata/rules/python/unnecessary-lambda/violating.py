handler = lambda value: process(value)
method = lambda value: self.process(value)
pair = lambda left, right: combine(left, right)


def once(handlers):
    handler = handlers[0]
    return lambda value: handler(value)
