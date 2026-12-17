def numbers(limit):
    for value in range(limit):
        yield value
    return limit


def words(text):
    yield text
    if text:
        return text
