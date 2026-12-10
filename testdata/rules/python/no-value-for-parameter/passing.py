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
