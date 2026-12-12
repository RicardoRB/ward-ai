def parse(text):
    one = int(text, 16)
    two = int(text[2:], 10)
    three = int(text[3:], 16)
    four = int(text[2:])
    five = int(text[:2], 16)
    note = "int(text[2:], 16)"
    # int(text[2:], 16)
    return one, two, three, four, five, note
