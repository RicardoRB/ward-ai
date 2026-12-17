class Counter {
  static created = 0;
  static label = "static total = 0; add() {}";
  total = 0;
  step = 1;
  constructor() {
    Counter.created++;
  }
  add() {
    this.total++;
  }
  mark = () => this.total;
  get value() {
    return this.total;
  }
  static reset() {}
  // total = 1;
}
class Empty {}
