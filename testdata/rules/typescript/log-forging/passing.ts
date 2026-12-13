export function numeric(req: any, logger: any) {
  const attempt = Number(req.query.attempt);
  logger.info('attempt ' + attempt);
}

export function constant(logger: any) {
  logger.info('started');
}

// The request line of an HTTP server cannot hold a raw CR or LF, so its url cannot forge a record.
export function requestUrl(req, logger) {
  logger.info('request for ' + req.url);
}
