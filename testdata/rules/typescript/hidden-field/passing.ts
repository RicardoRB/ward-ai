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
