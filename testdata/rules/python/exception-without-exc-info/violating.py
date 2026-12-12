def run(logger, task):
    try:
        task()
    except ValueError:
        logger.exception("failed", exc_info=False)
        log.exception("failed", exc_info=None)
