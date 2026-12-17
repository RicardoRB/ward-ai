def show(value):
    one = bin(value)[2:]
    two = oct(value)[2:]
    return one, two, hex(value)[2:]
