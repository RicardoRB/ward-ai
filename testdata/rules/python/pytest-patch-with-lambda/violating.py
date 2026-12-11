from unittest import mock
from unittest.mock import patch


def test_a():
    patch("pkg.mod.func", lambda: 1)
    mock.patch("pkg.mod.func", new=lambda: 1)
    patch.object(Thing, "method", lambda self: 1)
    mock.patch.object(Thing, "method", new=lambda self: 1)
