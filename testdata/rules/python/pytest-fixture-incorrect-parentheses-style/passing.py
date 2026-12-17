@pytest.fixture
def a(): pass


@pytest.fixture(scope='module')
def b(): pass

# @pytest.fixture()
_quoted = '@pytest.fixture()'
