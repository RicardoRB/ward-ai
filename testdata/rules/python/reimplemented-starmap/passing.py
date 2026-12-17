pairs = [(1, 2), (3, 4)]
a = [pow(*pair) for pair in pairs if pair]
b = [pow(y, x) for x, y in pairs]
c = [pow(x, 2) for x, y in pairs]
d = [pow(*pair, 2) for pair in pairs]
e = [pow(*other) for pair in pairs]
f = [pair for pair in pairs]
# [pow(*pair) for pair in pairs]
g = "[pow(*pair) for pair in pairs]"
