@pytest.mark.slow
def a(): pass


@pytest.mark.timeout(5)
def b(): pass

# @pytest.mark.slow()
_quoted = '@pytest.mark.slow()'
