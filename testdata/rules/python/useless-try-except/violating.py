def a():
    try:
        run()
    except ValueError:
        raise
    except KeyError:
        raise
