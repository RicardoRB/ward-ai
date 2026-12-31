from package import _hidden
import package._hidden
from package._internal import tool
from package import _used_at_run_time
from package import _Mixed
from package import _Never


def build(value: _Mixed):
    _used_at_run_time()
    return _Mixed(value)
