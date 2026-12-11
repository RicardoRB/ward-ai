def test_a():
    try:
        run()
    except ValueError as error:
        log(error)
        assert ready
    except KeyError:
        assert ready

# assert error
text = "assert error"
