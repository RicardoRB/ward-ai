const key = 'k';
const a = { [key]: 1, one: 2, ['__proto__']: 3 };
class C {
  ['constructor']() {}
  [key]() {}
}
