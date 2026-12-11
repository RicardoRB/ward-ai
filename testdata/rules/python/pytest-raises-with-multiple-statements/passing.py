import pytest


def test_a():
    with pytest.raises(ValueError):
        run()
    with pytest.raises(ValueError):
        for item in items:
            run(item)
    with open("name"):
        prepare()
        run()
    with pytest.raises(KeyError) as caught:
        lookup(1)

# with pytest.raises(ValueError)
text = "with pytest.raises(ValueError)"
