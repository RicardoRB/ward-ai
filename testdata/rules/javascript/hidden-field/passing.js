export class Counter {
  private count = 0;

  bump(step) {
    this.count = this.count + step;
  }
}

export class Shelf {
  #limit;
  #items = 0;

  get size() {
    return this.#items;
  }

  set size(next) {
    this.#items = next;
  }

  constructor(limit) {
    this.#limit = limit;
  }

  fits(size) {
    const items = this.#items + size;
    return items <= this.#limit;
  }
}
