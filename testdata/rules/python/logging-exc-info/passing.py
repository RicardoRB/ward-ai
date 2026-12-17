import logging

log = logging.getLogger(__name__)
try:
    work()
except Exception:
    log.exception('failed')
    log.error('failed')
    log.warning('failed', exc_info=True)

# log.error('failed', exc_info=True)
_quoted = "log.error('failed', exc_info=True)"
