import pytest


class Local:
    def raises(self, *rest):
        return 1


other = Local()
other.raises()
text = "pytest.raises()"  # pytest.raises()
text2 = """pytest.raises()"""
pytest.raises(ValueError)
pytest.raises(expected_exception=ValueError)


def test_message():
    with pytest.raises(match="bad input"):
        load()


def test_check():
    with pytest.raises(check=is_bad):
        load()
