import logging

logger = logging.getLogger(__name__)

logger.info("value %s", value)
logger.info(str(value))
logger.log(10, "value %s", value)
logger.info("value %s", format(value))
logger.info("value %s", str(first, second))
print("value", str(value))
# logger.info("value %s", str(value)) inside a comment
TEXT = "logger.info('value %s', str(value))"
