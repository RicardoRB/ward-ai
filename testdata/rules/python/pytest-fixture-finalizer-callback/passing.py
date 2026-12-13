def db():
    yield 1


def other(request):
    request.getfixturevalue('x')


def plain():
    request.addfinalizer(close)

# request.addfinalizer(close)
_quoted = 'request.addfinalizer(close)'


def test_close(request):
    request.addfinalizer(close)
