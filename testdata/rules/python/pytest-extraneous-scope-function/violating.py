@pytest.fixture(scope='function')
def a(): pass


@pytest.fixture(autouse=True, scope="function")
def b(): pass
