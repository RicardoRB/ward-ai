list(x)
# list(tuple(x))
_quoted = 'list(tuple(x))'
unique = sorted(set(values))
unique_list = list(set(values))
unique_tuple = tuple(set(values))
unique_key = sorted(set(values), key=len)
nested = sorted(set(item for item in values))
