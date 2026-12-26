export function name(req: any) {
  const key = req.query.key;
  process.env[key] = 'on';
}

export function value(req: any) {
  process.env.MODE = req.body.mode;
}

export function viaLocal(req: any) {
  const mode = req.headers['x-mode'];
  const copy = mode;
  process.env.MODE = copy;
}

export function both(req: any) {
  process.env[req.params.name] = req.body.value;
}
