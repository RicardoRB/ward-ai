try:
    pass
except (ValueError, TypeError):
    pass
# except (ValueError,):
_quoted = 'except (ValueError,):'


try:
    load()
except (*ERRORS,):
    raise
