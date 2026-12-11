
const settings = {
  get level() {
    return this.stored;
  },
  set level(value) {
    this.stored = value;
  },
  other: 1,
};
class Store {
  set name(value) {
    this.n = value;
  }
  get name() {
    return this.n;
  }
  static get name() {
    return 'Store';
  }
  static set name(value) {}
  size() {
    return 1;
  }
}
// const o = { get a() {}, b: 1, set a(v) {} };
const text = 'class A { get a() {} b() {} set a(v) {} }';
