class A {
  foo() {}
  static foo() {}
  get x() { return 1; }
  set x(v) {}
  static get y() { return 1; }
  static set y(v) {}
}
class Factory {
  static create() {}
  create() {}
  static async build() {}
  build() {}
}
