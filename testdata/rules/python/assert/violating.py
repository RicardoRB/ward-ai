def f(x):
    assert x > 0
    assert x, 'x is required'


from typing import TYPE_CHECKING

if TYPE_CHECKING:
    pass
else:
    assert value


TYPE_CHECKING = True

if TYPE_CHECKING:
    assert value
