import logging

logger = logging.getLogger(__name__)


def report():
    logger.exception("something went wrong")


logging.exception("at module level")
