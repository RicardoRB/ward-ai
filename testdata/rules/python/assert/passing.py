import pytest

def test_f():
    assert 1 > 0

# assert x > 0
_quoted = 'assert x > 0'


from typing import TYPE_CHECKING

if TYPE_CHECKING:
    assert isinstance(value, int)
