export function load(req: any) {
  return require(req.query.plugin);
}

export function loadNamed(req: any) {
  const name = req.params.name;
  const mod = require('./plugins/' + name);
  return mod.run();
}
