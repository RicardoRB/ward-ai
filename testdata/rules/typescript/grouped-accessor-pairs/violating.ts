
const settings = {
  get level() {
    return this.stored;
  },
  other: 1,
  set level(value) {
    this.stored = value;
  },
};
class Store {
  set name(value) {
    this.n = value;
  }
  size() {
    return 1;
  }
  get name() {
    return this.n;
  }
}
