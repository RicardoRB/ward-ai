import pytest


def test_a():
    with pytest.warns(UserWarning, match="bad"):
        run()
    with pytest.warns(FutureWarning):
        run()
    with pytest.warns((UserWarning, FutureWarning)):
        run()

# pytest.warns(Warning)
text = "pytest.warns(Warning)"
