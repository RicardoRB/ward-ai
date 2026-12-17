import logging

logger = logging.getLogger(__name__)

logger.info("created", extra={"request_id": 1, "user": "ward"})
logger.info("created", extra=context)
logger.info("created", extra={context_name: 1})
other.info("created", extra={"name": 1})
# logger.info("created", extra={"name": 1}) inside a comment
TEXT = "logger.info('created', extra={'name': 1})"
