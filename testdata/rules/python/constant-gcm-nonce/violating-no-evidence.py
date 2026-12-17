def seal(box, data):
    return box.encrypt(b"123456789012", data, None)
