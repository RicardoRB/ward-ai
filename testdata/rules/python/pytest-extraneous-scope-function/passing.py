@pytest.fixture
def a(): pass


@pytest.fixture(scope='module')
def b(): pass

# @pytest.fixture(scope='function')
_quoted = "@pytest.fixture(scope='function')"
