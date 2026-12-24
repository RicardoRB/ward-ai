class A extends B {
  constructor() {
    super();
    this.x = 1;
  }
}
class E {
  constructor() {
    this.y = 1;
  }
}
class F extends G {
  constructor(type, init, from, to) {
    super(type, init), this.from = from, this.to = to;
  }
}
class H extends I {
  constructor(a) {
    (super(a), this.x = 1);
  }
}
class J extends K {
  constructor(a) {
    super(a), this.x = 1;
    this.y = 2;
  }
}
class Loud extends Set {
  constructor(item) {
    super();
    super.add(item);
    super.add(this.size);
    super[item](this);
  }
}
