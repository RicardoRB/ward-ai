pairs = [(1, 2), (3, 4)]
a = [pow(*pair) for pair in pairs]
b = [pow(x, y) for x, y in pairs]
c = list(pow(*pair) for pair in pairs)
d = [pow(x, y, z) for x, y, z in [(1, 2, 3)]]
