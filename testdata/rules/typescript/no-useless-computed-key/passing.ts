const key = 'k';
const a = { [key]: 1, one: 2, ['__proto__']: 3 };
class C {
  ['constructor']() {}
  [key]() {}
}
export function keyed(index: number, prefix: string) {
  return { [`--item-${index}`]: 1, [`${prefix}a`]: 2, [`plain`]: 3 };
}
