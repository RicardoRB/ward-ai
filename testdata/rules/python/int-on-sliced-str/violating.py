def parse(text):
    one = int(text[2:], 16)
    two = int("0b101"[2:], 2)
    return one, two, int(text.strip()[2:], 8)
