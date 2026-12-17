import logging

log = logging.getLogger(__name__)
log.info('user %s', name)
log.info('a' 'b')
total = 'user ' + name
log.info(total)

# log.info('user ' + name)
_quoted = "log.info('user ' + name)"
