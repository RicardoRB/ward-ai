export function pollute(target: any, payload: any) {
  target.__proto__ = payload;
}

export function nested(target: any) {
  target['__proto__']['admin'] = true;
}

export function dynamicKey(target: any, key: string, value: any) {
  target[key]['__proto__'] = value;
  target.constructor.prototype.admin = value;
}

export function requestKey(obj: any, req: any) {
  obj[req.body.key] = req.body.value;
}

export function spreadLiteral(x: any, payload: any) {
  x.__proto__ = { ...payload };
}

export function dynamicValue(x: any, payload: any) {
  x.__proto__ = { a: payload };
}

export function otherReceiver(x: any, proto: any) {
  (x as any).__proto__ = proto;
}
