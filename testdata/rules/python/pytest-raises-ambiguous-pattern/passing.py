import re

import pytest


def test_messages():
    with pytest.raises(ValueError, match=r"bad value: 1\.5"):
        raise ValueError("bad value: 1.5")
    with pytest.raises(ValueError, match=re.escape("bad value: 1.5")):
        raise ValueError("bad value: 1.5")
    with pytest.raises(ValueError, match="plain words"):
        raise ValueError("plain words")
    with pytest.raises(ValueError, match="^anchored.*pattern$"):
        raise ValueError("anchored pattern")
    with pytest.raises(ValueError, match="tab\\.dot"):
        raise ValueError("tab.dot")

# pytest.raises(ValueError, match="bad value: 1.5")
TEXT = 'pytest.raises(ValueError, match="bad value: 1.5")'
