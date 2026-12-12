export function safe(target: any, payload: any) {
  Object.assign(target, payload);
}

export function map(key: any, value: any) {
  const values = new Map();
  values.set(key, value);
  return values;
}

export const fixtures = [
  '__proto__=polluted; constructor=ctor',
  "__proto__[polluted]=yes",
  `__proto__=${1}`,
  /__proto__=a/,
];
export function parse(form: any) {
  return post(form, '__proto__=a&__proto__=b');
}

export function constantLiteral(x: any) {
  x.__proto__ = { a: 1 };
  x['__proto__'] = { name: 'base', ok: true, none: null };
}
// target.__proto__ = payload;
const quoted1032 = "target.__proto__ = payload;";
const templated1032 = `target.__proto__ = payload;`; // ward #1032

export class OwnPrototype extends Error {
  constructor(readonly fixed: string) {
    super();
    const proto = new.target.prototype;
    (this as any).__proto__ = proto;
    this.__proto__ = proto;
  }
}
