from . import _local
from .sibling import _helper
from package import public
from package import __version__
import package as _alias
from package import tool as _tool
# from package import _hidden inside a comment
TEXT = "from package import _hidden"
from _typeshed import SupportsRead
from _typeshed.wsgi import WSGIApplication
import _typeshed
import _typeshed.wsgi
# names that only type annotations write
from vendor import _Positional, _Variadic, _Keyword, _Mapping
from vendor import _Plain, _Result, _Field
from vendor import _Quoted as Quoted


def accept(first: _Positional, /, *args: _Variadic, last: _Keyword = None, **kwargs: _Mapping):
    return first, args, last, kwargs


def produce(value: _Plain) -> _Result:
    field: _Field = value
    later: "Quoted" = field
    return later
