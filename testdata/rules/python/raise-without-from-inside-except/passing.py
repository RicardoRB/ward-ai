try:
    pass
except ValueError as e:
    raise TypeError() from e
try:
    pass
except ValueError as caught:
    raise caught
