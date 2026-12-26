def f(a, b):
    return a


f(1, 2)
f(1, b=2)


def make_thing(db, kind):
    return db


def test_it(make_thing):
    make_thing()


def receiver(first, second):
    return first


def dispatch(factory):
    receiver = factory()
    receiver = receiver()
    return receiver


def send(a, b, c, d):
    return a


send(1, 2, 'it\'s', 4)
send(1, 2, "say \"x\"", 4)
send(1, 2, 'a, b', ')')
send(1, 2, "tab\\", 'x')
send(1, 2, 3, d='it\'s')
