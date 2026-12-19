export function fixed() {
  process.env.MODE = 'on';
}

export function fixedKey(req: any) {
  const key = 'HOME';
  process.env[key] = 'x';
  process.env.PORT = 8080;
}

export function converted(req: any) {
  process.env.LIMIT = Number(req.query.limit);
  process.env.PAGE = parseInt(req.query.page, 10);
}

export function read(req: any) {
  const value = process.env[req.query.key];
  return value;
}

export function otherObject(req: any) {
  const settings = {};
  settings[req.query.key] = req.body.value;
  return settings;
}

export function unrelated(key: any) {
  process.env[key] = 'on';
}
