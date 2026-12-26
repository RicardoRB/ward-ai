class A {
  constructor() {
    this.x = 1;
  }
}
class C extends D {
  constructor() {
    super();
  }
}
class Loud extends Set {
  constructor(items) {
    super();
    for (const item of items) super.add(item);
    super[kind](items);
    super.a.b();
    (super.add(1), this.ready = true);
  }
}
