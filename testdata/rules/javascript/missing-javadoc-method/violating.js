export function total(values) {
  return values.reduce((a, b) => a + b, 0);
}

export class Cart {
  add(item) {}

  /** Removes the item. */
  remove(item) {}
}
