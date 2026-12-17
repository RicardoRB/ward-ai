class Counter {
  static created = 0;
  static label = "static total = 0; add() {}";
  total = 0;
  readonly step = 1;
  constructor() {
    Counter.created++;
  }
  add(): void {
    this.total++;
  }
  mark = () => this.total;
  get value(): number {
    return this.total;
  }
  static reset(): void {}
  // total = 1;
}
class Empty {}
