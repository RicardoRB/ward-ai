export class Counter {
  private count: number = 0;

  bump(step: number): void {
    this.count = this.count + step;
  }
}

export class Shelf {
  readonly #limit: number;
  #items = 0;

  get size(): number {
    return this.#items;
  }

  set size(next: number) {
    this.#items = next;
  }

  constructor(limit: number) {
    this.#limit = limit;
  }

  fits(size: number): boolean {
    const items = this.#items + size;
    return items <= this.#limit;
  }
}

export class Registry {
  private value = 0;

  static total(items: number[]): number {
    let sum = 0;
    for (const value of items) {
      sum += value;
    }
    return sum;
  }
}
