import logging

logger = logging.getLogger(__name__)

logger.info("created", extra={"name": "ward", "request_id": 1})
logger.error("failed", extra={"request_id": 1, "message": "oops"})
