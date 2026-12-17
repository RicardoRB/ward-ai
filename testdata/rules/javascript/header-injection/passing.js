export function constant(res) {
  res.setHeader('X-Origin', 'internal');
}

export function numeric(req, res) {
  const version = Number(req.query.version);
  res.setHeader('X-Version', 'v' + version);
}

export function routePattern(req, res) {
  res.setHeader('X-Route', req.route.path);
}
