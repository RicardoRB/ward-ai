
class Formatter {
  constructor(private readonly scale: number) {}
  static create(): Formatter {
    return new Formatter(2);
  }
  apply(items: number[]): number[] {
    return items.map((item) => item * this.scale);
  }
  override toString(): string {
    return 'fixed';
  }
  abstract total(): number;
  get size(): number {
    return this.scale;
  }
  declare check: string;
}
// class A { m() { return 1; } }
const text = 'class A { m() { return 1; } }';
