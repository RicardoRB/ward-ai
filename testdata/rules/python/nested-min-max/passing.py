max(1, min(2, value))
# max(1, max(2, value))
_quoted = 'max(1, max(2, value))'
min(min(values, key=abs), limit)
max(max(found, default=0), limit)
max(floor, max(rows, key=len, default=()))

one = min(min(a, b, key=len), c)
two = min(min(a, b), c, key=len)
three = max(max(a, b, key=len), c, key=str)
four = max(max(a, default=0), b)
