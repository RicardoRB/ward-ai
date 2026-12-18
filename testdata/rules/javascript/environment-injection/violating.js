export function name(req) {
  const key = req.query.key;
  process.env[key] = 'on';
}

export function value(req) {
  process.env.MODE = req.body.mode;
}

export function viaLocal(req) {
  const mode = req.headers['x-mode'];
  const copy = mode;
  process.env.MODE = copy;
}

export function both(req) {
  process.env[req.params.name] = req.body.value;
}
