class Counter {
  static created = 0;
  total = 0;
  constructor() {
    Counter.created++;
  }
  add() {
    this.total++;
  }
  step = 1;
  static limit = 10;
  constructor2() {}
  get value() {
    return this.total;
  }
  mark = () => this.total;
}
