import sys

if sys.version_info >= (3, 8):
    import importlib.metadata as metadata
else:
    import importlib_metadata as metadata

if sys.version_info < (3, 9):
    from typing_extensions import Annotated
elif sys.version_info > (3, 11):
    pass

if sys.version_info[0] >= 3:
    text = str
