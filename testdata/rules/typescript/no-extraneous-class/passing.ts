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

function Marker() { return (target: unknown) => target; }
@Marker()
class Tagged {}

// class Empty {}
const quoted1032 = "class Empty {}";
const templated1032 = `class Empty {}`; // ward #1032
