def show(value):
    one = f"{value:b}"
    two = bin(value)[3:]
    three = bin(value)[:2]
    four = hex(value)
    five = format(value, "x")
    note = "bin(value)[2:]"
    # bin(value)[2:]
    return one, two, three, four, five, note
