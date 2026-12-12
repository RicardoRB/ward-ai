class Counter {
  static created = 0;
  total = 0;
  constructor() {
    Counter.created++;
  }
  add(): void {
    this.total++;
  }
  step = 1;
  static limit = 10;
  constructor2() {}
  get value(): number {
    return this.total;
  }
  mark = () => this.total;
}
