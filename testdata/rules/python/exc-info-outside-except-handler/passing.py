import logging

logger = logging.getLogger(__name__)

try:
    run()
except ValueError as error:
    logger.warning("failed", exc_info=True)
    if error:
        logger.info("again", exc_info=True)
logger.info("status")
logger.info("status", exc_info=False)
logger.info("status", exc_info=captured)
# logger.info("x", exc_info=True) inside a comment
TEXT = "logger.info('x', exc_info=True)"
