
const settings = {
  set level(value) {
    this.stored = value;
  },
};
class Store {
  set name(value) {
    this.n = value;
  }
  get other() {
    return 1;
  }
  static set mode(value) {}
  get mode() {
    return 2;
  }
}
