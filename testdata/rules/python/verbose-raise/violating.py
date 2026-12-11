def a():
    try:
        run()
    except ValueError as error:
        log()
        raise error
