import logging

log = logging.getLogger(__name__)
try:
    work()
except Exception:
    log.exception('failed', exc_info=True)
