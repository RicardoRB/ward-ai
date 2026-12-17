@fixture
@mark.usefixtures("database")
def client():
    return object()
