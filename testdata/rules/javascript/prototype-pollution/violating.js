export function pollute(target, payload) {
  target.__proto__ = payload;
}

export function nested(target) {
  target['__proto__']['admin'] = true;
}

export function dynamicKey(target, key, value) {
  target[key]['__proto__'] = value;
  target.constructor.prototype.admin = value;
}

export function requestKey(obj, req) {
  obj[req.body.key] = req.body.value;
}

export function spreadLiteral(x, payload) {
  x.__proto__ = { ...payload };
}

export function dynamicValue(x, payload) {
  x.__proto__ = { a: payload };
}
