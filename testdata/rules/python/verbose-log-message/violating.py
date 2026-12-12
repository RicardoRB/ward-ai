import logging

logger = logging.getLogger(__name__)

try:
    run()
except ValueError as error:
    logger.exception("failed: %s", error)
    logger.exception(f"failed: {error}")
