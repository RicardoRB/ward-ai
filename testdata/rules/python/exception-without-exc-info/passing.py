def run(logger, task):
    try:
        task()
    except ValueError:
        logger.exception("failed")
        logger.exception("failed", exc_info=True)
        logger.error("failed", exc_info=False)
        text = 'logger.exception("failed", exc_info=False)'
        # logger.exception("failed", exc_info=False)
        return text
