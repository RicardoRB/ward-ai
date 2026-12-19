def a():
    try:
        run()
    except ValueError as error:
        raise
    except KeyError as error:
        raise error from None
    except TypeError as error:
        raise RuntimeError(error) from error
    except OSError as error:
        raise other from error

# raise error
text = "raise error"
