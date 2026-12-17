import pytest


def test_other_name():
    with pytest.raises(OSError) as info:
        run()
    other = 1
    assert other
