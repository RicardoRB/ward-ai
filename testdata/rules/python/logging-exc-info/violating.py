import logging

log = logging.getLogger(__name__)
try:
    work()
except Exception:
    log.error('failed', exc_info=True)
    logging.error('failed', exc_info=True)
