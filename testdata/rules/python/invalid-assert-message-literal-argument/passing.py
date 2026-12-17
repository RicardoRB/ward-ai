def check(ok):
    assert ok, "a message"
    assert ok, f"{ok} failed"
    assert ok
    assert ok, message()


# assert ok, 42
TEXT = "assert ok, 42"
