import pytest


@pytest.fixture
def client(database):
    return database


@pytest.mark.usefixtures("database")
def test_client():
    pass


# @pytest.mark.usefixtures("database") inside a comment
TEXT = '@pytest.mark.usefixtures("database")'
