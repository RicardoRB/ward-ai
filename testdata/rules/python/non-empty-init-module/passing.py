"""Package docs."""
from typing import TYPE_CHECKING

from .core import run

if TYPE_CHECKING:
    from .types import Kind

try:
    import fast
except ImportError:
    pass

__version__ = "1.0"
__all__ = ["run", "Kind"]


def __getattr__(name):
    raise AttributeError(name)

# def helper(): return 1
"""def helper(): return 1"""
