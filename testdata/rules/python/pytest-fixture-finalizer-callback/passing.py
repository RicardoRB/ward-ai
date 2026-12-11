def db():
    yield 1


def other(request):
    request.getfixturevalue('x')

# request.addfinalizer(close)
_quoted = 'request.addfinalizer(close)'
