out = map(add, a, b)
out = starmap(add, pairs)
out = starmap(add, list(zip(a, b)))

# out = starmap(add, zip(a, b))
_quoted = 'out = starmap(add, zip(a, b))'
