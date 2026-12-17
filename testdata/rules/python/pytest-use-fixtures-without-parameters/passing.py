@pytest.mark.usefixtures('db')
def a(): pass


@pytest.mark.slow
def b(): pass

# @pytest.mark.usefixtures()
_quoted = '@pytest.mark.usefixtures()'
