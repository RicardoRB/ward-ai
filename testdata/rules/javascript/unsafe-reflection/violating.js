export function load(req) {
  return require(req.query.plugin);
}

export function loadNamed(req) {
  const name = req.params.name;
  const mod = require('./plugins/' + name);
  return mod.run();
}
