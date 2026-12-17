from unittest import mock
from unittest.mock import patch


def test_a():
    patch("pkg.mod.func", return_value=1)
    patch("pkg.mod.func", new=other)
    patch("pkg.mod.func", mock.Mock())
    patch.object(Thing, "method", autospec=True)
    patch.dict(environment, {"key": "value"})
    other.patch("pkg.mod.func", lambda: 1)

# patch(target, lambda: 1)
text = "patch(target, lambda: 1)"
