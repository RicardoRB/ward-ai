import logging

logger = logging.getLogger(__name__)

try:
    run()
except ValueError as error:
    logger.exception("failed")
    logger.exception("failed: %s", other)
    logger.error("failed: %s", error)
    logger.exception("the word error is only text")
# logger.exception("failed: %s", error) inside a comment
TEXT = "logger.exception('failed: %s', error)"
