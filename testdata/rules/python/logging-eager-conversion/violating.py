import logging

logger = logging.getLogger(__name__)

logger.info("value %s", str(value))
logger.debug("value %r and %s", repr(value), ascii(other))
