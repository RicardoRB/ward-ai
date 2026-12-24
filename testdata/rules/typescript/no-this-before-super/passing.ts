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
  x: number;
  constructor(a: number) {
    super(a), this.x = 1;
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
