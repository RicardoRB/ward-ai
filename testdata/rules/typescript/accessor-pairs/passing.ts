
const settings = {
  get level() {
    return this.stored;
  },
  set level(value) {
    this.stored = value;
  },
  get only() {
    return 1;
  },
};
class Store {
  get name() {
    return this.n;
  }
  set name(value) {
    this.n = value;
  }
  static get mode() {
    return 2;
  }
  static set mode(value) {}
}
// const o = { set a(v) {} };
const text = 'class A { set a(v) {} }';
