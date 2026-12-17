import operator

add = operator.add
swapped = lambda left, right: right + left
three = lambda a, b, c: a + b
default = lambda a, b=1: a + b
single = lambda a: a + 1
called = lambda a, b: f(a) + b
same = lambda a, b: a + a
# add = lambda left, right: left + right
TEXT = "lambda left, right: left + right"
