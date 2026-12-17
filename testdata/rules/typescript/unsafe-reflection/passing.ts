export function fixed() {
  return require('./plugins/default');
}

export function chosen(req: any) {
  const known: any = { csv: require('./plugins/csv'), json: require('./plugins/json') };
  return known[req.query.kind];
}

// require(req.query.plugin);
const quoted1032 = "require(req.query.plugin);";
const templated1032 = `require(req.query.plugin);`; // ward #1032
