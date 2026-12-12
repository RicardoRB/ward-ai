handler = process
other = lambda value: process(value, 1)
swapped = lambda left, right: combine(right, left)
self_call = lambda value: value.process(value)
default = lambda value=1: process(value)
empty = lambda: process()
# handler = lambda value: process(value)
_text = "lambda value: process(value)"
