import sys

if sys.version_info >= (3, 11):
    import tomllib as toml_reader
else:
    import tomli as toml_reader

try:
    import fastjson
except ImportError:
    try:
        import slowjson as fastjson
    except ImportError:
        fastjson = None


def parse(text):
    if fastjson is None:
        return toml_reader.loads(text)
    return fastjson.loads(text)


import datetime
from typing import TypeAlias

Moment: TypeAlias = "datetime.datetime"
