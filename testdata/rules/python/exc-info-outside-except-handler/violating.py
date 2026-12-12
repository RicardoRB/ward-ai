import logging

logger = logging.getLogger(__name__)


def report():
    logger.info("status", exc_info=True)


logging.warning("start", exc_info=True)
