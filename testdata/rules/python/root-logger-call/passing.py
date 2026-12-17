import logging

log = logging.getLogger(__name__)
log.info('started')
logging.basicConfig()
logging.getLogger().setLevel(10)

# logging.info('started')
_quoted = "logging.info('started')"
