export class Counter {
  private count: number = 0;

  bump(count: number): void {
    this.count = count;
  }
}

export class Limits {
  static max = 1;

  static clamp(max: number): number {
    return max;
  }
}
