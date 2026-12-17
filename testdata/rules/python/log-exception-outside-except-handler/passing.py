import logging

logger = logging.getLogger(__name__)

try:
    run()
except ValueError:
    logger.exception("failed")
    if retry:
        logging.exception("again")
logger.error("plain")
# logger.exception("inside a comment")
TEXT = "logger.exception('x')"
