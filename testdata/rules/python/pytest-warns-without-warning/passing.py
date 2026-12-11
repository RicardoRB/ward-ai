import pytest


class Local:
    def warns(self, *rest):
        return 1


other = Local()
other.warns()
text = "pytest.warns()"  # pytest.warns()
text2 = """pytest.warns()"""
pytest.warns(UserWarning)
pytest.warns(expected_warning=UserWarning)
