class Counter {
  count = 0;
  static create() {
    return new Counter();
  }
}

class Child extends Counter {}

class Plain {
  constructor() {
    this.ready = true;
  }
}


// class Empty {}
const quoted1032 = "class Empty {}";
const templated1032 = `class Empty {}`; // ward #1032
