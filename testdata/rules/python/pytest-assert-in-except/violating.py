def test_a():
    try:
        run()
    except ValueError as error:
        assert str(error) == "bad"
