def same(timeout, other):
    expected = Timeout(timeout=(None, 5.0, None, 7.5))
    ok = timeout == Timeout(5.0, pool=60.0)
    return other == lookup(3, 9) and timeout[4] == other
