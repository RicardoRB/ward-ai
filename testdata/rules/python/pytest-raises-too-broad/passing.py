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


def test_inspected():
    with pytest.raises(OSError) as info:
        run()
    assert "missing" in str(info.value)
    with pytest.raises(ValueError) as problem:
        run()
    text_of_problem = str(problem.value)
    assert text_of_problem


def test_checked():
    with pytest.raises(ValueError, check=is_bad):
        load()
