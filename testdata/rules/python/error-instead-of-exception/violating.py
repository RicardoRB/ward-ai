import logging

logger = logging.getLogger(__name__)

try:
    run()
except ValueError:
    logger.error("failed")
except KeyError:
    if retry:
        logging.getLogger("x").error("missing key")
