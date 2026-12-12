try:
    run()
except ValueError as error:
    logger.exception("failed: %s", error)
