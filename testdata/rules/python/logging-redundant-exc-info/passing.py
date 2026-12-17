import logging

log = logging.getLogger(__name__)
try:
    work()
except Exception:
    log.exception('failed')
    log.exception('failed', exc_info=False)

# log.exception('failed', exc_info=True)
_quoted = "log.exception('failed', exc_info=True)"
