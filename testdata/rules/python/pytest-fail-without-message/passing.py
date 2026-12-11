import pytest
from other import fail


def test_a():
    pytest.fail("broken")
    pytest.fail(msg="broken")
    pytest.fail(reason="broken")
    pytest.fail(*details)
    fail()
    pytest.skip()

# pytest.fail()
text = "pytest.fail()"
