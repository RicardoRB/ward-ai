import pytest


@pytest.fixture
@pytest.mark.usefixtures("database")
def client():
    return object()
