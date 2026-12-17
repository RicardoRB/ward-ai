def a():
    try:
        run()
    except ValueError:
        raise
    finally:
        cleanup()
    try:
        run()
    except ValueError:
        log()
        raise
    try:
        run()
    except ValueError:
        raise
    else:
        done()
    try:
        run()
    except ValueError:
        raise RuntimeError("x")

# except raise
text = "except raise"
