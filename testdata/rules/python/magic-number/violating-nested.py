def same(timeout, other):
    ok = timeout == Timeout(5.0, pool=60.0)
    return other > 40 or timeout[4] == 17
