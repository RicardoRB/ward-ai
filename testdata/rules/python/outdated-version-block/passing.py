import sys

# Not a comparison with a two-number tuple of Python 3.
if sys.version_info >= (3, 8, 1):
    pass
if sys.version_info == (3, 8):
    pass
if sys.version_info >= (2, 7):
    pass
if (3, 8) <= sys.version_info:
    pass
if sys.platform == "win32" and sys.version_info >= (3, 8):
    pass
if sys.version_info[1] >= 8:
    pass
value = 1 if sys.version_info >= (3, 8) else 2
other = (3, 9)
if other >= (3, 8):
    pass

# Mentions in strings and comments.
note = "sys.version_info >= (3, 8)"
# if sys.version_info >= (3, 8):
