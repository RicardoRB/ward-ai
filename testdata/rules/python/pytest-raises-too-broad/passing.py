import pytest


def test_a():
    with pytest.raises(ValueError, match="bad"):
        run()
    with pytest.raises(KeyError):
        run()
    with pytest.raises((ValueError, TypeError)):
        run()
    with pytest.raises(Exception, match=r"x"):
        run()

# pytest.raises(Exception)
text = "pytest.raises(Exception)"
