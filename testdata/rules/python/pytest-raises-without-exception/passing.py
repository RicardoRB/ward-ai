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
